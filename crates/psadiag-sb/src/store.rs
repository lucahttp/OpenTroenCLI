//! SQLite-backed catalogue store with FTS5 full-text search and VIN anchoring.
//!
//! The store is a *catalogue engine*, not a copy of the OEM catalogue: it holds
//! whatever dataset the operator imports, and every record keeps its `source` so
//! imported data is always attributable.
//!
//! Import semantics are **idempotent**: importing the same dataset twice leaves the
//! store in the same state, with the same number of rows.

use rusqlite::{params, Connection};
use serde_json::json;
use std::path::{Path, PathBuf};

use crate::error::{Result, SbError};
use crate::model::{
    Brand, Dataset, DatasetMeta, SearchFilters, SearchKind, SearchResult, VehicleIdentity,
    VehicleModel,
};

/// Re-export so callers can name the store error type without importing `crate::error`.
pub use crate::error::SbError as StoreError;

/// Store configuration.
#[derive(Debug, Clone)]
pub struct StoreConfig {
    /// Path of the SQLite database file. `:memory:` gives an ephemeral store.
    pub path: PathBuf,
    /// Create the schema when it does not exist yet.
    pub create_if_missing: bool,
}

impl StoreConfig {
    /// Configuration for a database file.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            create_if_missing: true,
        }
    }

    /// Configuration for an in-memory database.
    pub fn memory() -> Self {
        Self {
            path: PathBuf::from(":memory:"),
            create_if_missing: true,
        }
    }
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS vehicle_models (
    model_code      TEXT PRIMARY KEY,
    brand           TEXT NOT NULL,
    commercial_name TEXT NOT NULL,
    years_from      INTEGER NOT NULL,
    years_to        INTEGER NOT NULL,
    platform_code   TEXT,
    source          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS engine_variants (
    code            TEXT PRIMARY KEY,
    designation     TEXT NOT NULL,
    displacement_cc INTEGER NOT NULL,
    power_kw        INTEGER NOT NULL,
    fuel            TEXT NOT NULL,
    gearbox         TEXT NOT NULL,
    model_codes     TEXT NOT NULL,
    source          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS parts (
    part_number        TEXT PRIMARY KEY,
    reference          TEXT,
    designation        TEXT NOT NULL,
    group_name         TEXT NOT NULL,
    position           TEXT,
    price_ref          TEXT,
    applies_to_models  TEXT NOT NULL,
    source             TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS part_groups (
    code         TEXT PRIMARY KEY,
    designation  TEXT NOT NULL,
    parent_code  TEXT,
    source       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS diagrams (
    id                 TEXT PRIMARY KEY,
    title              TEXT NOT NULL,
    system             TEXT NOT NULL,
    document_ref       TEXT,
    page_from          INTEGER,
    page_to            INTEGER,
    revision           TEXT,
    applies_to_models  TEXT NOT NULL,
    source             TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS manuals (
    id                 TEXT PRIMARY KEY,
    title              TEXT NOT NULL,
    section            TEXT NOT NULL,
    document_ref       TEXT,
    applies_to_models  TEXT NOT NULL,
    source             TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS torque_specs (
    id           TEXT PRIMARY KEY,
    subject      TEXT NOT NULL,
    value        TEXT NOT NULL,
    unit         TEXT NOT NULL,
    applies_to   TEXT NOT NULL,
    source       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS maintenance_ops (
    id               TEXT PRIMARY KEY,
    title            TEXT NOT NULL,
    interval_km      INTEGER,
    interval_months  INTEGER,
    applies_to       TEXT NOT NULL,
    source           TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS dataset_meta (
    name                   TEXT PRIMARY KEY,
    format_version         INTEGER NOT NULL,
    imported_at            TEXT NOT NULL,
    source                 TEXT NOT NULL,
    vehicle_models_count   INTEGER NOT NULL,
    engine_variants_count  INTEGER NOT NULL,
    parts_count            INTEGER NOT NULL,
    part_groups_count      INTEGER NOT NULL,
    diagrams_count         INTEGER NOT NULL,
    manuals_count          INTEGER NOT NULL,
    torque_specs_count     INTEGER NOT NULL,
    maintenance_ops_count  INTEGER NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS catalogue_fts USING fts5(
    kind        UNINDEXED,
    doc_id      UNINDEXED,
    title,
    body,
    model_codes,
    system      UNINDEXED,
    grp         UNINDEXED,
    tokenize = "unicode61 remove_diacritics 2"
);
"#;

/// The record tables, with the label used to report their counts.
const RECORD_TABLES: [(&str, &str); 8] = [
    ("vehicle_models", "VehicleModel"),
    ("engine_variants", "EngineVariant"),
    ("parts", "Part"),
    ("part_groups", "PartGroup"),
    ("diagrams", "Diagram"),
    ("manuals", "Manual"),
    ("torque_specs", "TorqueSpec"),
    ("maintenance_ops", "MaintenanceOp"),
];

/// Indexed catalogue store.
pub struct Store {
    conn: Connection,
    path: PathBuf,
}

impl Store {
    /// Open (or create) a store from a configuration.
    pub fn open(config: &StoreConfig) -> Result<Self> {
        let conn = Connection::open(&config.path).map_err(|e| {
            SbError::Sqlite(e)
        })?;
        let store = Self {
            conn,
            path: config.path.clone(),
        };
        if config.create_if_missing {
            store.create_schema()?;
        }
        Ok(store)
    }

    /// Open a store backed by an in-memory database.
    pub fn in_memory() -> Result<Self> {
        Self::open(&StoreConfig::memory())
    }

    /// Path of the backing database.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Create the schema (idempotent).
    pub fn create_schema(&self) -> Result<()> {
        self.conn.execute_batch(SCHEMA)?;
        Ok(())
    }

    /// Import a dataset, replacing the previous contents.
    ///
    /// The record tables are cleared first, so the store ends up holding exactly
    /// the records of the imported dataset and nothing else. Importing the same
    /// dataset twice leaves the store in the same state, with the same number of
    /// rows, and the full-text index is rebuilt from the record tables so that
    /// re-importing cannot duplicate index rows.
    ///
    /// Returns the number of records written.
    pub fn import_dataset(&mut self, dataset: &Dataset) -> Result<usize> {
        self.create_schema()?;
        let tx = self.conn.transaction()?;

        // Clear the previous contents so an import replaces rather than merges.
        for (table, _) in RECORD_TABLES.iter() {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }

        for m in &dataset.vehicle_models {
            tx.execute(
                "INSERT OR REPLACE INTO vehicle_models
                 (model_code, brand, commercial_name, years_from, years_to, platform_code, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    m.model_code,
                    serde_json::to_string(&m.brand)?,
                    m.commercial_name,
                    m.years_from,
                    m.years_to,
                    m.platform_code,
                    m.source,
                ],
            )?;
        }

        for e in &dataset.engine_variants {
            tx.execute(
                "INSERT OR REPLACE INTO engine_variants
                 (code, designation, displacement_cc, power_kw, fuel, gearbox, model_codes, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    e.code,
                    e.designation,
                    e.displacement_cc,
                    e.power_kw,
                    serde_json::to_string(&e.fuel)?,
                    serde_json::to_string(&e.gearbox)?,
                    serde_json::to_string(&e.model_codes)?,
                    e.source,
                ],
            )?;
        }

        for p in &dataset.parts {
            tx.execute(
                "INSERT OR REPLACE INTO parts
                 (part_number, reference, designation, group_name, position, price_ref,
                  applies_to_models, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    p.part_number,
                    p.reference,
                    p.designation,
                    p.group,
                    p.position,
                    p.price_ref,
                    serde_json::to_string(&p.applies_to_models)?,
                    p.source,
                ],
            )?;
        }

        for g in &dataset.part_groups {
            tx.execute(
                "INSERT OR REPLACE INTO part_groups (code, designation, parent_code, source)
                 VALUES (?1, ?2, ?3, ?4)",
                params![g.code, g.designation, g.parent_code, g.source],
            )?;
        }

        for d in &dataset.diagrams {
            tx.execute(
                "INSERT OR REPLACE INTO diagrams
                 (id, title, system, document_ref, page_from, page_to, revision,
                  applies_to_models, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    d.id,
                    d.title,
                    d.system,
                    d.document_ref,
                    d.page_from,
                    d.page_to,
                    d.revision,
                    serde_json::to_string(&d.applies_to_models)?,
                    d.source,
                ],
            )?;
        }

        for m in &dataset.manuals {
            tx.execute(
                "INSERT OR REPLACE INTO manuals
                 (id, title, section, document_ref, applies_to_models, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    m.id,
                    m.title,
                    m.section,
                    m.document_ref,
                    serde_json::to_string(&m.applies_to_models)?,
                    m.source,
                ],
            )?;
        }

        for t in &dataset.torque_specs {
            tx.execute(
                "INSERT OR REPLACE INTO torque_specs (id, subject, value, unit, applies_to, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    t.id,
                    t.subject,
                    t.value,
                    t.unit,
                    serde_json::to_string(&t.applies_to)?,
                    t.source,
                ],
            )?;
        }

        for op in &dataset.maintenance_ops {
            tx.execute(
                "INSERT OR REPLACE INTO maintenance_ops
                 (id, title, interval_km, interval_months, applies_to, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    op.id,
                    op.title,
                    op.interval_km,
                    op.interval_months,
                    serde_json::to_string(&op.applies_to)?,
                    op.source,
                ],
            )?;
        }

        // Rebuild the full-text index from the record tables so that re-importing
        // the same dataset cannot duplicate index rows.
        tx.execute("DELETE FROM catalogue_fts", [])?;
        rebuild_fts(&tx)?;

        let meta = DatasetMeta::from_dataset("catalogue".to_string(), dataset);
        tx.execute(
            "INSERT OR REPLACE INTO dataset_meta
             (name, format_version, imported_at, source, vehicle_models_count,
              engine_variants_count, parts_count, part_groups_count, diagrams_count,
              manuals_count, torque_specs_count, maintenance_ops_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                meta.name,
                meta.format_version,
                meta.imported_at,
                meta.source,
                meta.vehicle_models_count,
                meta.engine_variants_count,
                meta.parts_count,
                meta.part_groups_count,
                meta.diagrams_count,
                meta.manuals_count,
                meta.torque_specs_count,
                meta.maintenance_ops_count,
            ],
        )?;

        let written = dataset.vehicle_models.len()
            + dataset.engine_variants.len()
            + dataset.parts.len()
            + dataset.part_groups.len()
            + dataset.diagrams.len()
            + dataset.manuals.len()
            + dataset.torque_specs.len()
            + dataset.maintenance_ops.len();

        tx.commit()?;
        Ok(written)
    }

    /// Metadata of the imported dataset, if any.
    pub fn meta(&self) -> Result<Option<DatasetMeta>> {
        let mut stmt = self.conn.prepare(
            "SELECT name, format_version, imported_at, source, vehicle_models_count,
                    engine_variants_count, parts_count, part_groups_count, diagrams_count,
                    manuals_count, torque_specs_count, maintenance_ops_count
             FROM dataset_meta LIMIT 1",
        )?;
        let mut rows = stmt.query([])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some(DatasetMeta {
            name: row.get(0)?,
            format_version: row.get(1)?,
            imported_at: row.get(2)?,
            source: row.get(3)?,
            vehicle_models_count: row.get(4)?,
            engine_variants_count: row.get(5)?,
            parts_count: row.get(6)?,
            part_groups_count: row.get(7)?,
            diagrams_count: row.get(8)?,
            manuals_count: row.get(9)?,
            torque_specs_count: row.get(10)?,
            maintenance_ops_count: row.get(11)?,
        }))
    }

    /// All vehicle models in the catalogue.
    pub fn vehicle_models(&self) -> Result<Vec<VehicleModel>> {
        let mut stmt = self.conn.prepare(
            "SELECT model_code, brand, commercial_name, years_from, years_to, platform_code, source
             FROM vehicle_models ORDER BY model_code",
        )?;
        let rows = stmt.query_map([], |row| {
            let brand_raw: String = row.get(1)?;
            let brand: Brand = serde_json::from_str(&brand_raw).unwrap_or(Brand::Unknown(brand_raw));
            Ok(VehicleModel {
                model_code: row.get(0)?,
                brand,
                commercial_name: row.get(2)?,
                years_from: row.get(3)?,
                years_to: row.get(4)?,
                platform_code: row.get(5)?,
                source: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for m in rows {
            out.push(m?);
        }
        Ok(out)
    }

    /// Number of records of each kind currently stored.
    pub fn counts(&self) -> Result<Vec<(String, usize)>> {
        let mut out = Vec::new();
        for (table, label) in RECORD_TABLES.iter() {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            let n: usize = self.conn.query_row(&sql, [], |r| r.get(0))?;
            out.push((label.to_string(), n));
        }
        Ok(out)
    }

    /// Full-text search across the catalogue.
    ///
    /// The query is passed to FTS5 as a phrase, so arbitrary user input cannot
    /// produce an FTS5 syntax error.
    pub fn search(
        &self,
        query: &str,
        filters: &SearchFilters,
        limit: usize,
    ) -> Result<Vec<SearchResult>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let phrase = format!("\"{}\"", trimmed.replace('"', ""));
        let fetch = (limit.saturating_mul(10)).max(100) as i64;

        let mut stmt = self.conn.prepare(
            "SELECT kind, doc_id, title,
                    snippet(catalogue_fts, 3, '', '', '…', 12),
                    model_codes, system, grp, bm25(catalogue_fts)
             FROM catalogue_fts
             WHERE catalogue_fts MATCH ?1
             ORDER BY bm25(catalogue_fts)
             LIMIT ?2",
        )?;

        let rows = stmt.query_map(params![phrase, fetch], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, f64>(7)?,
            ))
        })?;

        let mut out: Vec<SearchResult> = Vec::new();
        for r in rows {
            let (kind_raw, doc_id, title, snippet, model_codes_raw, system, group, score) = r?;
            let Some(kind) = parse_search_kind(&kind_raw) else {
                continue;
            };
            let model_codes: Vec<String> =
                serde_json::from_str(&model_codes_raw).unwrap_or_default();

            if let Some(want) = &filters.kind {
                if &kind != want {
                    continue;
                }
            }
            if let Some(model) = &filters.model_code {
                if !model_codes.iter().any(|m| m == model) {
                    continue;
                }
            }
            if let Some(sys) = &filters.system {
                if !system.eq_ignore_ascii_case(sys) {
                    continue;
                }
            }
            if let Some(grp) = &filters.group {
                if !group.eq_ignore_ascii_case(grp) {
                    continue;
                }
            }

            out.push(SearchResult {
                kind,
                id: doc_id,
                title,
                snippet,
                model_codes,
                score: -score,
            });
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    /// Anchor a VIN to a brand and the candidate model codes of that brand.
    ///
    /// Only the WMI (first three characters) is decoded; the build date, factory
    /// and OPR are left empty because decoding them requires the OEM VIN tables,
    /// which this project deliberately does not ship.
    pub fn identify_vin(&self, vin: &str) -> Result<VehicleIdentity> {
        let wmi: String = vin.chars().take(3).collect();
        let brand = Brand::from_wmi(&wmi);
        let models = self.vehicle_models()?;
        let model_candidates = models
            .iter()
            .filter(|m| m.brand == brand)
            .map(|m| m.model_code.clone())
            .collect();
        Ok(VehicleIdentity {
            vin: vin.to_string(),
            brand,
            model_candidates,
            build_date: None,
            factory: None,
            opr: None,
        })
    }
}

fn parse_search_kind(raw: &str) -> Option<SearchKind> {
    match raw {
        "Part" => Some(SearchKind::Part),
        "Diagram" => Some(SearchKind::Diagram),
        "Manual" => Some(SearchKind::Manual),
        "TorqueSpec" => Some(SearchKind::TorqueSpec),
        "MaintenanceOp" => Some(SearchKind::MaintenanceOp),
        _ => None,
    }
}

/// Rebuild the FTS index from the record tables.
fn rebuild_fts(tx: &rusqlite::Transaction<'_>) -> Result<()> {
    {
        let mut stmt = tx.prepare(
            "SELECT part_number, designation, group_name, applies_to_models
             FROM parts",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for r in rows {
            let (id, designation, group, models) = r?;
            tx.execute(
                "INSERT INTO catalogue_fts (kind, doc_id, title, body, model_codes, system, grp)
                 VALUES (?1, ?2, ?3, ?4, ?5, '', ?6)",
                params!["Part", id, id, designation, models, group],
            )?;
        }
    }
    {
        let mut stmt = tx.prepare(
            "SELECT id, title, system, document_ref, applies_to_models FROM diagrams",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        for r in rows {
            let (id, title, system, doc_ref, models) = r?;
            let body = json!({ "document_ref": doc_ref }).to_string();
            tx.execute(
                "INSERT INTO catalogue_fts (kind, doc_id, title, body, model_codes, system, grp)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, '')",
                params!["Diagram", id, title, body, models, system],
            )?;
        }
    }
    {
        let mut stmt = tx.prepare(
            "SELECT id, title, section, document_ref, applies_to_models FROM manuals",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        for r in rows {
            let (id, title, section, doc_ref, models) = r?;
            let body = json!({ "section": section, "document_ref": doc_ref }).to_string();
            tx.execute(
                "INSERT INTO catalogue_fts (kind, doc_id, title, body, model_codes, system, grp)
                 VALUES (?1, ?2, ?3, ?4, ?5, '', '')",
                params!["Manual", id, title, body, models],
            )?;
        }
    }
    {
        let mut stmt = tx.prepare("SELECT id, subject, value, unit, applies_to FROM torque_specs")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        for r in rows {
            let (id, subject, value, unit, applies) = r?;
            let body = json!({ "value": value, "unit": unit }).to_string();
            tx.execute(
                "INSERT INTO catalogue_fts (kind, doc_id, title, body, model_codes, system, grp)
                 VALUES (?1, ?2, ?3, ?4, ?5, '', '')",
                params!["TorqueSpec", id, subject, body, applies],
            )?;
        }
    }
    {
        let mut stmt =
            tx.prepare("SELECT id, title, applies_to FROM maintenance_ops")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        for r in rows {
            let (id, title, applies) = r?;
            tx.execute(
                "INSERT INTO catalogue_fts (kind, doc_id, title, body, model_codes, system, grp)
                 VALUES (?1, ?2, ?3, '', ?4, '', '')",
                params!["MaintenanceOp", id, title, applies],
            )?;
        }
    }
    Ok(())
}
