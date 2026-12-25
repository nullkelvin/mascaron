plugins {
    `java-library`
    alias(libs.plugins.publish)
}

dependencies {
    api(project(":"))
}
