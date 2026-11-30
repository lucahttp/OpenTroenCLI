$device = Get-PnpDevice -InstanceId 'USB\VID_103A&PID_F008*'
if ($device) {
    Write-Host "Found device: " $device.InstanceId
    Write-Host "Current status: " $device.Status
    Write-Host "Class: " $device.Class
    
    # Uninstall the device
    Write-Host "Uninstalling device..."
    $device | Remove-PnpDevice -Force -Confirm:$false
    
    # Wait a bit
    Start-Sleep -Seconds 2
    
    # Scan for hardware changes to reinstall
    Write-Host "Scanning for hardware changes..."
    $null = (New-Object -ComObject Shell.Application).NameSpace(17).ParseName("").InvokeVerb("ScanHardwareChanges")
    
    Start-Sleep -Seconds 3
    
    # Check again
    $device2 = Get-PnpDevice -InstanceId 'USB\VID_103A&PID_F008*'
    if ($device2) {
        Write-Host "After reinstall:"
        Write-Host "  Status: " $device2.Status
        Write-Host "  Class: " $device2.Class
        Write-Host "  Driver: " $device2.DriverVersion
    }
}