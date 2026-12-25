plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.publish)
}

android {
    namespace = "dev.mascaron.android"
    compileSdk = 36
    defaultConfig {
        minSdk = 26
        aarMetadata.minCompileSdk = 34
    }
}

dependencies {
    api(project(":"))
}
