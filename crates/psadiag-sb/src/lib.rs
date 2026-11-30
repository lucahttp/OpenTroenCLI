#[cfg(feature = "sqlite")]
pub mod store;

pub mod error;
pub mod importer;
pub mod model;

pub use error::{SbError, Result};
pub use importer::{import_dataset, validate_dataset, merge_datasets, create_synthetic_dataset};
pub use model::{
    Dataset, VehicleModel, EngineVariant, Part, PartGroup, Diagram, Manual,
    TorqueSpec, MaintenanceOp, Brand, FuelType, GearboxType,
    SearchResult, SearchKind, SearchFilters, VehicleIdentity, DatasetMeta,
    PARTS_CSV_HEADERS,
};

#[cfg(feature = "sqlite")]
pub use store::{Store, StoreConfig, StoreError};