cmake_minimum_required(VERSION 3.16)

project(framefork_kde_wallpaper VERSION 0.1.0 LANGUAGES NONE)

include(GNUInstallDirs)

set(FRAMEFORK_PLUGIN_ID "org.framefork.kde")
set(FRAMEFORK_PACKAGE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/package")
set(FRAMEFORK_ARCHIVE "${CMAKE_CURRENT_BINARY_DIR}/framefork-kde-wallpaper.zip")

if(NOT EXISTS "${FRAMEFORK_PACKAGE_DIR}/metadata.json")
    message(FATAL_ERROR "KDE wallpaper package metadata.json is missing")
endif()

if(NOT EXISTS "${FRAMEFORK_PACKAGE_DIR}/contents/ui/main.qml")
    message(FATAL_ERROR "KDE wallpaper package contents/ui/main.qml is missing")
endif()

add_custom_target(package
    COMMAND "${CMAKE_COMMAND}" -E tar cf "${FRAMEFORK_ARCHIVE}" --format=zip metadata.json contents
    WORKING_DIRECTORY "${FRAMEFORK_PACKAGE_DIR}"
    BYPRODUCTS "${FRAMEFORK_ARCHIVE}"
    COMMENT "Packaging Framefork KDE Plasma wallpaper plugin"
    VERBATIM
)

install(
    DIRECTORY "${FRAMEFORK_PACKAGE_DIR}/"
    DESTINATION "${CMAKE_INSTALL_DATADIR}/plasma/wallpapers/${FRAMEFORK_PLUGIN_ID}"
    COMPONENT kde-wallpaper
)

message(STATUS "Framefork KDE wallpaper plugin: ${FRAMEFORK_PLUGIN_ID}")
message(STATUS "Build archive with: cmake --build <build-dir> --target package")
