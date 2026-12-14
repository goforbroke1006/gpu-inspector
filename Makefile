APP      := gpu-inspector
DIST     := dist

LINUX_TARGET   := x86_64-unknown-linux-gnu
WINDOWS_TARGET := x86_64-pc-windows-gnu
WINDOWS_LINKER := x86_64-w64-mingw32-gcc
MACOS_ARM64_TARGET := aarch64-apple-darwin
MACOS_AMD64_TARGET := x86_64-apple-darwin

.PHONY: setup build build-linux-amd64 build-windows-64 build-macos build-macos-arm64 build-macos-amd64 clean

all: clean setup build

setup:
	./setup.sh

build: build-linux-amd64 build-windows-64

build-linux-amd64:
	rustup target add $(LINUX_TARGET)
	cargo build --release --target $(LINUX_TARGET)
	mkdir -p $(DIST)
	cp target/$(LINUX_TARGET)/release/$(APP) $(DIST)/$(APP)-linux-amd64

build-windows-64:
	@command -v $(WINDOWS_LINKER) >/dev/null || { \
		echo "error: $(WINDOWS_LINKER) not found. Install it: sudo apt install mingw-w64"; exit 1; }
	rustup target add $(WINDOWS_TARGET)
	CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$(WINDOWS_LINKER) \
		cargo build --release --target $(WINDOWS_TARGET)
	mkdir -p $(DIST)
	cp target/$(WINDOWS_TARGET)/release/$(APP).exe $(DIST)/$(APP)-windows-64.exe

# macOS builds need Apple's SDK: run these on a Mac (either architecture
# can build both). build-macos also produces a universal binary.
build-macos: build-macos-arm64 build-macos-amd64
	lipo -create -output $(DIST)/$(APP)-macos-universal \
		$(DIST)/$(APP)-macos-arm64 $(DIST)/$(APP)-macos-amd64

build-macos-arm64:
	rustup target add $(MACOS_ARM64_TARGET)
	cargo build --release --target $(MACOS_ARM64_TARGET)
	mkdir -p $(DIST)
	cp target/$(MACOS_ARM64_TARGET)/release/$(APP) $(DIST)/$(APP)-macos-arm64

build-macos-amd64:
	rustup target add $(MACOS_AMD64_TARGET)
	cargo build --release --target $(MACOS_AMD64_TARGET)
	mkdir -p $(DIST)
	cp target/$(MACOS_AMD64_TARGET)/release/$(APP) $(DIST)/$(APP)-macos-amd64

clean:
	cargo clean
	rm -rf $(DIST)
