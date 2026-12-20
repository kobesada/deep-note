# Written by Claude (Anthropic AI assistant, model Claude Opus 5.5).
# Wraps the CLAP bundle built by `cargo xtask bundle` into an AUv2 (.component)
# using clap-wrapper. Run via ./build.sh rather than directly.
cmake_minimum_required(VERSION 3.21)
set(CMAKE_OSX_DEPLOYMENT_TARGET 11.0 CACHE STRING "")
project(synth_au VERSION 0.1.0 LANGUAGES C CXX OBJC OBJCXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(SYNTH_CLAP "${CMAKE_CURRENT_SOURCE_DIR}/../target/bundled/Deep Note.clap")
if(NOT EXISTS "${SYNTH_CLAP}")
    message(FATAL_ERROR "Missing ${SYNTH_CLAP} - run `cargo xtask bundle synth_plugin --release` first")
endif()

include(FetchContent)
# lets clap-wrapper fetch its own dependencies (CLAP SDK, Apple AudioUnitSDK)
set(CLAP_WRAPPER_DOWNLOAD_DEPENDENCIES TRUE CACHE BOOL "" FORCE)
FetchContent_Declare(clap-wrapper
    GIT_REPOSITORY https://github.com/free-audio/clap-wrapper.git
    GIT_TAG v0.9.1
    GIT_SHALLOW TRUE)
FetchContent_MakeAvailable(clap-wrapper)

add_library(Synth_auv2 MODULE)
target_add_auv2_wrapper(
    TARGET Synth_auv2
    OUTPUT_NAME "Deep Note"
    BUNDLE_IDENTIFIER "cz.kobes.synth.auv2"
    BUNDLE_VERSION "${PROJECT_VERSION}"
    MANUFACTURER_NAME "Kobes"
    MANUFACTURER_CODE "Kobs"   # 4 chars, at least one uppercase
    SUBTYPE_CODE "Synt"        # 4 chars, unique per manufacturer
    INSTRUMENT_TYPE "aumu"     # music device (instrument)
    MACOS_EMBEDDED_CLAP_LOCATION "${SYNTH_CLAP}"
)

# Note: CMake rewrites the bundle's Info.plist with its default on every configure,
# dropping clap-wrapper's AudioComponents entry. build.sh copies clap-wrapper's
# generated plist back and re-signs the bundle after each build.
