APP      := gpu-inspector
DIST     := dist

LINUX_TARGET   := x86_64-unknown-linux-gnu
WINDOWS_TARGET := x86_64-pc-windows-gnu
WINDOWS_LINKER := x86_64-w64-mingw32-gcc

.PHONY: setup build build-linux-amd64 build-windows-64 clean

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

clean:
	cargo clean
	rm -rf $(DIST)
