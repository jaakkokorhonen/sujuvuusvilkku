cmake_minimum_required(VERSION 3.22)
project(kojelautakamera C)
# libx264.a tulee skriptistä x264.sh, polku Gradlelta.
add_library(x264 STATIC IMPORTED)
set_target_properties(x264 PROPERTIES IMPORTED_LOCATION ${X264_DIR}/lib/libx264.a)
add_library(x264jni SHARED x264jni.c)
target_include_directories(x264jni PRIVATE ${X264_DIR}/include)
target_link_libraries(x264jni x264 log m)
