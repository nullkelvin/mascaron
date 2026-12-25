plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.publish)
}

android {
    namespace = "dev.mascaron.maker"
    compileSdk = 36
    ndkVersion = "28.2.13676358"
    defaultConfig {
        minSdk = 26
        aarMetadata.minCompileSdk = 34
        ndk.abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        consumerProguardFiles("keep.pro")
    }
    // The names and options are the same classes as in the Java version. The work is done by the C version
    sourceSets["main"].java.directories += layout.buildDirectory.dir("shared").get().asFile.path
    externalNativeBuild.cmake.path = file("src/main/cpp/CMakeLists.txt")
}

val shared = tasks.register<Copy>("shared") {
    from("../java/src/main/java") { include("**/Made*.java", "**/Maker*.java", "**/Bits.java") }
    into(layout.buildDirectory.dir("shared"))
}
tasks.configureEach { if (name.startsWith("pre") && name.endsWith("Build") || name.endsWith("ourcesJar")) dependsOn(shared) }
