import java.io.FileInputStream
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val stormSigningProps = Properties().apply {
    val secretsDir = System.getenv("STORM_SECRETS_DIR")
        ?: (project.findProperty("stormSecretsDir") as? String)
    val propsPath = System.getenv("STORM_SIGNING_PROPS")
        ?: (project.findProperty("stormSigningProps") as? String)
        ?: secretsDir?.let { "$it/storm_signing.properties" }
    if (!propsPath.isNullOrBlank()) {
        val secretsFile = file(propsPath)
        if (secretsFile.exists()) {
            FileInputStream(secretsFile).use { load(it) }
        }
    }
}

android {
    namespace = "com.storm.ps4pkgsender"
    compileSdk = 36

    buildFeatures {
        buildConfig = true
    }

    defaultConfig {
        applicationId = "com.storm.ps4pkgsender"
        targetSdk = 36
        minSdk = 26
        versionCode = 20800
        versionName = "2.8.0"
        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    signingConfigs {
        create("stormUnifiedRelease") {
            // Dedicated STORM_KEYSTORE_FILE avoids collision with StormInstaller's public .cer STORM_PUBLIC_CER_FILE
            val keystorePath = System.getenv("STORM_KEYSTORE_FILE")
                ?: stormSigningProps.getProperty("STORM_KEYSTORE_FILE")
                ?: stormSigningProps.getProperty("STORM_CERT_FILE")
            if (!keystorePath.isNullOrBlank() && file(keystorePath).exists()) {
                storeFile = file(keystorePath)
                storePassword = System.getenv("STORM_CERT_PASSWORD") ?: stormSigningProps.getProperty("STORM_CERT_PASSWORD")
                keyAlias = System.getenv("STORM_KEY_ALIAS") ?: stormSigningProps.getProperty("STORM_KEY_ALIAS")
                keyPassword = System.getenv("STORM_KEY_PASSWORD") ?: stormSigningProps.getProperty("STORM_KEY_PASSWORD")
                enableV1Signing = true
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            isShrinkResources = false
            signingConfig = signingConfigs.getByName("stormUnifiedRelease")
        }
        debug {
            val unified = signingConfigs.getByName("stormUnifiedRelease")
            signingConfig = if (unified.storeFile != null) unified else signingConfigs.getByName("debug")
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
}
