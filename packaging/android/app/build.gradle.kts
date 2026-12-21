plugins {
    id("com.android.application")
}

// The app's version, from the workspace Cargo.toml (package.sh passes it).
val appVersion: String = (findProperty("appVersion") as String?) ?: "0.0.0"
val versionParts = appVersion.split("-")[0].split(".").map { it.toIntOrNull() ?: 0 } + listOf(0, 0, 0)

android {
    namespace = "io.github.helionacon.jerasim"
    compileSdk = 35

    defaultConfig {
        applicationId = "io.github.helionacon.jerasim"
        // Android 8 and later; the Galaxy A54 and the Tab S9 FE run Android 13 or later.
        minSdk = 29
        targetSdk = 35
        // Every CI build gets a higher number (the run number), so Android installs it as an update.
        val build = (System.getenv("GITHUB_RUN_NUMBER") ?: "0").toIntOrNull() ?: 0
        versionCode = (versionParts[0] * 10_000 + versionParts[1] * 100 + versionParts[2]) * 10_000 + build % 10_000
        versionName = appVersion
    }

    signingConfigs {
        // A release keystore when the repository has one (secrets ANDROID_KEYSTORE_*), else the
        // debug key, which every device installs from but no store accepts.
        create("release") {
            val store = System.getenv("ANDROID_KEYSTORE_FILE")
            if (store != null && file(store).exists()) {
                storeFile = file(store)
                val password = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                storePassword = password
                // Alias and key password are optional: by default the key is "jerasim" and
                // shares the keystore's password.
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")?.takeIf { it.isNotEmpty() } ?: "jerasim"
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")?.takeIf { it.isNotEmpty() } ?: password
            } else {
                initWith(getByName("debug"))
            }
        }
    }

    buildTypes {
        getByName("release") {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("release")
        }
    }

    // One APK per processor: arm64-v8a for both phones and tablets, x86_64 for the emulator.
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "x86_64")
            isUniversalApk = false
        }
    }

    packaging {
        jniLibs {
            // Extracted to disk as NativeActivity expects on every Android version it supports.
            useLegacyPackaging = true
        }
    }
}
