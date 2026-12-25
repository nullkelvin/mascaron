plugins {
    `java-library`
    alias(libs.plugins.publish)
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.compose) apply false
}

// Every Java module, this one included
allprojects {
    plugins.withType<JavaLibraryPlugin> {
        tasks.withType<JavaCompile>().configureEach {
            options.encoding = "UTF-8"
            options.release = 8 // Android 8 has no newer classes
            options.compilerArgs.add("-Xlint:-options")
        }
        tasks.withType<Javadoc>().configureEach {
            (options as StandardJavadocDocletOptions).addStringOption("Xdoclint:all,-missing", "-quiet")
        }
        tasks.withType<Jar>().configureEach {
            from(rootDir.resolve("../../LICENSE")) { into("META-INF") }
        }
        tasks.named<Jar>("jar") {
            manifest.attributes("Automatic-Module-Name" to if (project == rootProject) "dev.mascaron" else "dev.mascaron.${project.name.removePrefix("mascaron-")}")
        }
    }
}

// The same script and pictures as for every other player, instead of unit tests
val compare = tasks.register<JavaExec>("compare") {
    group = "verification"
    description = "Compares this player with the shared reference in spec/tests."
    classpath = sourceSets.test.get().runtimeClasspath
    mainClass = "dev.mascaron.Check"
    args(rootDir.resolve("../.."))
}
tasks.test { enabled = false }
tasks.check { dependsOn(compare) }
