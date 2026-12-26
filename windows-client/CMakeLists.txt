cmake_minimum_required(VERSION 3.25)
project(deskpal_client LANGUAGES CXX)

# Ship without requiring a separately installed Visual C++ runtime.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# Connections without TLS exist only for development (CLAUDE.md, PLAN §5.5, ADR-009): compiled in
# only when this option is ON and the configuration is not Release. Release builds never have it.
option(DESKPAL_DEV_BUILD "Allow --insecure-dev (unencrypted) connections in non-Release builds" ON)

add_executable(deskpal-client WIN32
    src/main.cpp
    src/App.cpp
    src/net/Socket.cpp
    src/net/TlsStream.cpp
    src/net/Discovery.cpp
    src/security/Crypto.cpp
    src/security/ClientIdentity.cpp
    src/security/TrustStore.cpp
    src/link/LinkClient.cpp
    src/link/DataExchange.cpp
    src/link/FileTransfer.cpp
    src/audio/OpusDecoder.cpp
    src/audio/WasapiOutput.cpp
    src/audio/AudioClient.cpp
    src/video/H264Decoder.cpp
    src/video/Renderer.cpp
    src/probe/LatencyProbe.cpp
    src/input/InputForwarder.cpp
    src/input/KeyMap.cpp
    src/ui/ConnectionWindow.cpp
)

target_include_directories(deskpal-client PRIVATE src)

target_compile_definitions(deskpal-client PRIVATE
    UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX _WIN32_WINNT=0x0A00
    $<$<AND:$<BOOL:${DESKPAL_DEV_BUILD}>,$<NOT:$<CONFIG:Release>>>:DESKPAL_DEV_BUILD=1>
)

if(MSVC)
    target_compile_options(deskpal-client PRIVATE /W4 /permissive- /utf-8 /EHsc)
endif()

target_link_libraries(deskpal-client PRIVATE
    ws2_32 winmm secur32 crypt32 ncrypt bcrypt dnsapi shell32 ole32 comctl32 d3d11 dxgi d2d1 dwrite mfplat mfuuid mf wmcodecdspuuid
)

option(DESKPAL_BUILD_SETUP "Build per-user Windows installer (Release only)" OFF)
if(DESKPAL_BUILD_SETUP)
    if(NOT CMAKE_BUILD_TYPE STREQUAL "Release")
        message(FATAL_ERROR "Distribution requires Release")
    endif()
    enable_language(RC)
    file(TO_CMAKE_PATH "${CMAKE_CURRENT_BINARY_DIR}/deskpal-client.exe" SETUP_CLIENT)
    file(TO_CMAKE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/../NOTICE" SETUP_NOTICE)
    file(TO_CMAKE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/packaging/setup.manifest" SETUP_MANIFEST)
    configure_file(packaging/payload.rc.in payload.rc @ONLY)
    set_source_files_properties("${CMAKE_CURRENT_BINARY_DIR}/payload.rc" PROPERTIES
        OBJECT_DEPENDS "${CMAKE_CURRENT_BINARY_DIR}/deskpal-client.exe;${CMAKE_CURRENT_SOURCE_DIR}/../NOTICE;${CMAKE_CURRENT_SOURCE_DIR}/packaging/setup.manifest")
    add_executable(deskpal-setup WIN32 packaging/Setup.cpp "${CMAKE_CURRENT_BINARY_DIR}/payload.rc")
    add_dependencies(deskpal-setup deskpal-client)
    target_include_directories(deskpal-setup PRIVATE src)
    target_compile_definitions(deskpal-setup PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
    target_compile_options(deskpal-setup PRIVATE /W4 /permissive- /utf-8 /EHsc)
    target_link_options(deskpal-setup PRIVATE /MANIFEST:NO)
    target_link_libraries(deskpal-setup PRIVATE shell32 ole32 advapi32)
endif()

option(DESKPAL_BUILD_TESTS "Build focused native regression tests" OFF)
if(DESKPAL_BUILD_TESTS)
    enable_testing()
    add_executable(audio-probe tests/AudioProbe.cpp src/audio/OpusDecoder.cpp src/audio/WasapiOutput.cpp)
    target_include_directories(audio-probe PRIVATE src)
    target_compile_definitions(audio-probe PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX)
    target_link_libraries(audio-probe PRIVATE mfplat mfuuid ole32)
    add_test(NAME m8-audio-decoder-render COMMAND audio-probe)
    set_tests_properties(m8-audio-decoder-render PROPERTIES TIMEOUT 20)
    add_executable(trust-store-test
        tests/TrustStoreTest.cpp
        src/security/TrustStore.cpp
        src/security/ClientIdentity.cpp
        src/security/Crypto.cpp
    )
    target_include_directories(trust-store-test PRIVATE src)
    target_compile_definitions(trust-store-test PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX _WIN32_WINNT=0x0A00)
    if(MSVC)
        target_compile_options(trust-store-test PRIVATE /W4 /permissive- /utf-8 /EHsc)
    endif()
    target_link_libraries(trust-store-test PRIVATE crypt32 ncrypt bcrypt shell32 ole32)
    add_test(NAME trust-store-shared-address COMMAND trust-store-test)
    add_executable(file-transfer-test tests/FileTransferTest.cpp src/link/FileTransfer.cpp src/net/Socket.cpp src/net/TlsStream.cpp)
    target_include_directories(file-transfer-test PRIVATE src)
    target_compile_definitions(file-transfer-test PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX _WIN32_WINNT=0x0A00)
    if(MSVC)
        target_compile_options(file-transfer-test PRIVATE /W4 /permissive- /utf-8 /EHsc)
    endif()
    target_link_libraries(file-transfer-test PRIVATE ws2_32 secur32 crypt32)
    add_test(NAME m7-file-transfer COMMAND file-transfer-test)
    set_tests_properties(m7-file-transfer PROPERTIES TIMEOUT 60)
    add_executable(resume-client-test tests/ResumeClientTest.cpp src/link/LinkClient.cpp src/net/Socket.cpp src/net/TlsStream.cpp src/security/Crypto.cpp)
    target_include_directories(resume-client-test PRIVATE src)
    target_compile_definitions(resume-client-test PRIVATE UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX _WIN32_WINNT=0x0A00)
    if(MSVC)
        target_compile_options(resume-client-test PRIVATE /W4 /permissive- /utf-8 /EHsc)
    endif()
    target_link_libraries(resume-client-test PRIVATE ws2_32 secur32 crypt32 bcrypt)
    add_test(NAME m9-resume-client COMMAND resume-client-test)
    set_tests_properties(m9-resume-client PROPERTIES TIMEOUT 30 RUN_SERIAL TRUE)
endif()
