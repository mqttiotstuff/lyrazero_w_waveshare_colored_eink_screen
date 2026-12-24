# Custom Cross image for Luckfox Lyra Zero W (ARMv7 hard-float, glibc).
# The board runs Buildroot glibc 2.38. Ubuntu 22.04's armhf toolchain links
# against an older glibc, so the binary stays compatible with the board.

FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
ENV LANG=C.UTF-8

# gcc/g++ are the host compilers used by Cargo build scripts.
# The arm-linux-gnueabihf toolchain is the target linker for the board.
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        gcc \
        g++ \
        libc6-dev \
        gcc-arm-linux-gnueabihf \
        g++-arm-linux-gnueabihf \
        libc6-dev-armhf-cross \
        binutils-arm-linux-gnueabihf \
        pkg-config \
        make \
        cmake \
        && rm -rf /var/lib/apt/lists/*

# Cross looks up the linker from the target triple.
ENV CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc \
    CC_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-gcc \
    CXX_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-g++ \
    AR_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-ar \
    TARGET_CC=arm-linux-gnueabihf-gcc \
    TARGET_AR=arm-linux-gnueabihf-ar

RUN arm-linux-gnueabihf-gcc --version
