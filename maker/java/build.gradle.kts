plugins {
    `java-library`
    alias(libs.plugins.publish)
}

// Core.java and maker.bin are the maker's Rust code as Java: maker/build.sh writes them
sourceSets {
    main { java.srcDir("src/main/translated") }
    create("java9") { java.setSrcDirs(listOf("src/main/java9")) }
}

tasks.named<JavaCompile>("compileJava9Java") { options.release = 9 }

tasks.compileJava {
    val core = file("src/main/translated/dev/mascaron/maker/Core.java")
    doFirst { check(core.exists()) { "Run maker/build.sh first: it writes $core" } }
}

tasks.jar {
    into("META-INF/versions/9") { from(sourceSets["java9"].output) }
    into("META-INF") { from("../NOTICE") }
    manifest.attributes("Multi-Release" to true)
}

// The same faces as from every other maker, instead of unit tests
val compare = tasks.register<JavaExec>("compare") {
    group = "verification"
    description = "Compares this maker's faces with maker/test/expected.txt."
    classpath = files(tasks.jar) + sourceSets.test.get().output
    mainClass = "dev.mascaron.maker.Check"
    args(rootDir.resolve("../.."))
}
tasks.test { enabled = false }
tasks.check { dependsOn(compare) }
