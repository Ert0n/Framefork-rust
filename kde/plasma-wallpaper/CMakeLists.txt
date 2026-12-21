cmake_minimum_required(VERSION 3.16)

project(framefork_kde_wallpaper VERSION 0.2.0 LANGUAGES CXX)

include(GNUInstallDirs)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 6.4 REQUIRED COMPONENTS Core Gui Network Qml Quick)

set(FRAMEFORK_PLUGIN_ID "org.framefork.kde")
set(FRAMEFORK_PACKAGE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/package")
set(FRAMEFORK_BUILD_PACKAGE_DIR "${CMAKE_CURRENT_BINARY_DIR}/package")
set(FRAMEFORK_PLUGIN_OUTPUT_DIR "${FRAMEFORK_BUILD_PACKAGE_DIR}/contents/ui/bridge")
set(FRAMEFORK_ARCHIVE "${CMAKE_CURRENT_BINARY_DIR}/framefork-kde-wallpaper.zip")

if(NOT EXISTS "${FRAMEFORK_PACKAGE_DIR}/metadata.json")
    message(FATAL_ERROR "KDE wallpaper package metadata.json is missing")
endif()

if(NOT EXISTS "${FRAMEFORK_PACKAGE_DIR}/contents/ui/main.qml")
    message(FATAL_ERROR "KDE wallpaper package contents/ui/main.qml is missing")
endif()

file(COPY "${FRAMEFORK_PACKAGE_DIR}/" DESTINATION "${FRAMEFORK_BUILD_PACKAGE_DIR}")
file(MAKE_DIRECTORY "${FRAMEFORK_PLUGIN_OUTPUT_DIR}")

add_library(frameforkkdebridge MODULE
    src/daemonclient.h
    src/daemonclient.cpp
    src/frameimageitem.h
    src/frameimageitem.cpp
    src/qmlplugin.cpp
)

target_link_libraries(frameforkkdebridge
    PRIVATE
        Qt6::Core
        Qt6::Gui
        Qt6::Network
        Qt6::Qml
        Qt6::Quick
)

target_include_directories(frameforkkdebridge PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")

set_target_properties(frameforkkdebridge PROPERTIES
    OUTPUT_NAME "frameforkkdebridge"
    LIBRARY_OUTPUT_DIRECTORY "${FRAMEFORK_PLUGIN_OUTPUT_DIR}"
)

include(CTest)
if(BUILD_TESTING)
    configure_file(
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/bridge-smoke.qml"
        "${CMAKE_CURRENT_BINARY_DIR}/bridge-smoke.qml"
        COPYONLY
    )

    add_executable(framefork-kde-qml-smoke tests/qml-smoke.cpp)
    target_link_libraries(framefork-kde-qml-smoke PRIVATE Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick)
    add_dependencies(framefork-kde-qml-smoke frameforkkdebridge)

    add_test(
        NAME kde-qml-bridge-load
        COMMAND framefork-kde-qml-smoke "${CMAKE_CURRENT_BINARY_DIR}/bridge-smoke.qml"
    )
    set_tests_properties(kde-qml-bridge-load PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen"
    )
endif()

add_custom_target(package
    COMMAND "${CMAKE_COMMAND}" -E tar cf "${FRAMEFORK_ARCHIVE}" --format=zip metadata.json contents
    WORKING_DIRECTORY "${FRAMEFORK_BUILD_PACKAGE_DIR}"
    DEPENDS frameforkkdebridge
    BYPRODUCTS "${FRAMEFORK_ARCHIVE}"
    COMMENT "Packaging Framefork KDE Plasma wallpaper plugin"
    VERBATIM
)

install(
    DIRECTORY "${FRAMEFORK_BUILD_PACKAGE_DIR}/"
    DESTINATION "${CMAKE_INSTALL_DATADIR}/plasma/wallpapers/${FRAMEFORK_PLUGIN_ID}"
    COMPONENT kde-wallpaper
)

install(
    FILES "${CMAKE_CURRENT_SOURCE_DIR}/systemd/framefork-kde-daemon.service"
    DESTINATION "${CMAKE_INSTALL_DATADIR}/systemd/user"
    COMPONENT framefork-daemon
)

message(STATUS "Framefork KDE wallpaper plugin: ${FRAMEFORK_PLUGIN_ID}")
message(STATUS "Build archive with: cmake --build <build-dir> --target package")
