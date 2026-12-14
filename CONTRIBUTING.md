# GPU Inspector

## Structure

```text
gpu-inspector/
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── gpu.rs
│   ├── providers/
│   │   ├── nvidia.rs
│   │   ├── amd.rs
│   │   ├── intel.rs
│   │   ├── apple.rs
│   │   ├── vulkan.rs
│   │   └── dxgi.rs
│   ├── benchmark.rs
│   └── database.rs
└── data/
└── gpu_specs.json
```

## Format

```text
GPU Inspector v0.1.0

GPU #0
Vendor:          NVIDIA
Model:           GeForce RTX 3090
Chip:            GA102
VRAM:            24576 MiB
Free VRAM:       22528 MiB
Active cores:    10496
Total die cores: 10752
Disabled cores:  256
Damaged cores:   Unknown

GPU #1
Vendor:          NVIDIA
Model:           GeForce RTX 3060
Chip:            GA106
VRAM:            12288 MiB
Free VRAM:       11264 MiB
Active cores:    3584
Total die cores: 3840
Disabled cores:  256
Damaged cores:   Unknown

SUMMARY
GPUs:            2
Total VRAM:      36 GiB
Free VRAM:       33 GiB
```

