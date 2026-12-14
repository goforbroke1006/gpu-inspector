# GPU Inspector

Print count of GPU-s.
Print information about each GPU.

## Platforms

| OS      | Architectures                         | Source                                   |
|---------|---------------------------------------|------------------------------------------|
| Linux   | amd64                                 | sysfs, `pci.ids`, vendor tools           |
| Windows | amd64                                 | WMI, PnP properties, registry            |
| macOS   | arm64 (Apple Silicon), amd64 (Intel)  | `system_profiler SPDisplaysDataType`     |

On Apple Silicon the GPU uses unified memory, so VRAM is shown as shared.
