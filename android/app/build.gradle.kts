plugins {
    alias(libs.plugins.android.application)
}

// The first version = "..." in Cargo.toml is the paintrs package's own.
val crateVersion: String = Regex("""(?m)^version = "(\d+\.\d+\.\d+)"""")
    .find(rootProject.file("../Cargo.toml").readText())!!.groupValues[1]

// The Rust side is built by cargo-ndk into this folder, one subfolder per ABI.
val rustLibs = layout.buildDirectory.dir("rustJniLibs")
// -Pabis=x86_64 builds only what an emulator needs.
val abis = (providers.gradleProperty("abis").orNull ?: "arm64-v8a,armeabi-v7a,x86_64").split(",")

android {
    namespace = "net.bitplane.android.paintrs"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        applicationId = "net.bitplane.android.paintrs"
        // Android 11 lets an app save straight into the shared Pictures folder by path.
        minSdk = 30
        targetSdk = 37
        // The version is the paintrs crate's, which scripts/release.sh bumps.
        versionName = crateVersion
        versionCode = crateVersion.split(".").map(String::toInt).let { (major, minor, patch) ->
            require(minor <= 99 && patch <= 99) { "minor and patch must be <= 99: $crateVersion" }
            major * 10000 + minor * 100 + patch
        }
        ndk { abiFilters += abis }
    }

    // Release signing comes from the environment, so the keystore never lives in the repo. Without
    // it the release build is unsigned, as on pull requests. See android/README.md.
    val keystorePath = providers.environmentVariable("SIGNING_KEYSTORE_PATH").orNull
    signingConfigs {
        if (keystorePath != null) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = providers.environmentVariable("SIGNING_KEYSTORE_PASSWORD").get()
                keyAlias = providers.environmentVariable("SIGNING_KEY_ALIAS").get()
                keyPassword = providers.environmentVariable("SIGNING_KEY_PASSWORD").get()
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    sourceSets {
        getByName("main") { jniLibs.directories.add(rustLibs.get().asFile.path) }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }
}

// The editor is far too slow unoptimised, so even debug APKs carry a release build of the Rust.
val cargoBuild = tasks.register<Exec>("cargoBuild") {
    workingDir = file("../native")
    val args = mutableListOf("cargo", "ndk", "--platform", "30", "-o", rustLibs.get().asFile.path)
    abis.forEach { args += listOf("-t", it) }
    args += listOf("build", "--profile", "android", "--locked")
    commandLine(args)
    inputs.files(fileTree("../../src"), fileTree("../../assets"), file("../../Cargo.toml"),
        file("../../Cargo.lock"), file("../native/Cargo.toml"), fileTree("../native/src"))
    outputs.dir(rustLibs)
}
tasks.named("preBuild") { dependsOn(cargoBuild) }
