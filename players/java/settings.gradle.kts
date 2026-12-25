pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "mascaron"

fun module(name: String, folder: String) {
    include(name)
    project(":$name").projectDir = file(folder)
}
module("mascaron-swing", "swing")
module("mascaron-android", "../android")
module("mascaron-compose", "../android/compose")
module("mascaron-maker", "../../maker/java")
module("mascaron-maker-android", "../../maker/android")
