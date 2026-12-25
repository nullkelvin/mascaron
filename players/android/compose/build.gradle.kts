plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.publish)
}

android {
    namespace = "dev.mascaron.compose"
    compileSdk = 36
    defaultConfig {
        minSdk = 26
        aarMetadata.minCompileSdk = 34
    }
}

dependencies {
    api(project(":"))
    api(project(":mascaron-android"))
    api(libs.compose.foundation)
}
