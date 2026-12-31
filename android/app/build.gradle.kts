import java.io.ByteArrayOutputStream
import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    id("com.android.application")
}

// One version for the whole project: the one in the root Cargo.toml.
val cargoVersion: String = run {
    val manifest = rootDir.resolve("../Cargo.toml").readText()
    Regex("""(?s)\[workspace\.package\].*?^version\s*=\s*"(\d+\.\d+\.\d+)"""", RegexOption.MULTILINE)
        .find(manifest)?.groupValues?.get(1)
        ?: error("no [workspace.package] version in Cargo.toml")
}
// 0.9.10 -> 9010. Never goes down as long as no number passes 999.
val cargoVersionCode: Int = cargoVersion.split('.').let { (major, minor, patch) ->
    major.toInt() * 1_000_000 + minor.toInt() * 1_000 + patch.toInt()
}

android {
    namespace = "io.github.thanhngochoang.mystify"
    compileSdk { version = release(36) }
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "io.github.thanhngochoang.mystify"
        minSdk = 29
        targetSdk = 36
        versionName = cargoVersion
        versionCode = cargoVersionCode
    }

    // The release key stays outside of this repository: see "Android" in README.md.
    // An empty value counts as a missing one, since CI passes missing secrets that way.
    fun setting(name: String) = providers.environmentVariable(name).orNull?.takeIf { it.isNotEmpty() }
    val releaseKey = setting("MYSTIFY_ANDROID_KEYSTORE")?.let { store ->
        signingConfigs.create("release") {
            storeFile = file(store)
            storePassword = setting("MYSTIFY_ANDROID_KEYSTORE_PASSWORD")
            keyAlias = "mystify"
            keyPassword = storePassword
        }
    }

    buildTypes {
        release {
            // Without the key the APK comes out unsigned, and no phone installs it.
            signingConfig = releaseKey
            // Most of the libraries is never used: without this they are 11 MB of the APK.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            // Compressed: people download the APK itself, and this takes a third off. Android
            // unpacks the library when it installs, so it takes more room there.
            useLegacyPackaging = true
        }
    }

    lint {
        warningsAsErrors = false
        abortOnError = true
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

dependencies {
    // Must be the version android-activity 0.6 expects (its README): see crates/mystify-android.
    implementation("androidx.games:games-activity:4.4.0")
    // GameActivity is an AppCompatActivity, and the AAR does not bring these along.
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity:1.10.1")
    implementation("androidx.core:core:1.16.0")
    // For screen readers. AppCompat brings it anyway.
    implementation("androidx.customview:customview:1.1.0")
    implementation("androidx.media3:media3-common:1.11.2")
    implementation("androidx.media3:media3-session:1.11.2")

    testImplementation("junit:junit:4.13.2")
}

// The launcher icon comes from the logo the other platforms use, so there is one copy of it.
abstract class CopyLogo : DefaultTask() {
    @get:InputFile
    abstract val logo: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        val target = outputDir.get().asFile.resolve("drawable-nodpi")
        target.mkdirs()
        logo.get().asFile.copyTo(target.resolve("ic_logo.png"), overwrite = true)
    }
}

/**
 * Builds crates/mystify-android with cargo-ndk into a folder that goes into the APK as `lib/<abi>`.
 * Cargo decides what is out of date, so this task always runs.
 */
abstract class CargoNdk : DefaultTask() {
    @get:Input
    abstract val release: Property<Boolean>

    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val features: ListProperty<String>

    @get:Input
    @get:Optional
    abstract val jobs: Property<String>

    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        val home = System.getProperty("user.home")
        val cargoBin = System.getenv("CARGO_HOME")?.let { "$it/bin" } ?: "$home/.cargo/bin"
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        exec.exec {
            workingDir = workspace.get().asFile
            // rustup's cargo first: a package manager's cargo has no Android targets.
            environment("PATH", cargoBin + File.pathSeparator + System.getenv("PATH"))
            environment("ANDROID_NDK_HOME", ndk.get().asFile.absolutePath)
            val args = mutableListOf(
                "$cargoBin/cargo", "ndk",
                "--platform", "29",
                "-o", out.absolutePath,
            )
            abis.get().forEach { args += listOf("-t", it) }
            args += listOf("build", "-p", "mystify-android", "--locked")
            if (release.get()) args += "--release"
            if (features.get().isNotEmpty()) args += listOf("--features", features.get().joinToString(","))
            jobs.orNull?.let { args += listOf("-j", it) }
            commandLine(args)
        }
        verifyAlignment(out)
    }

    /** Android 15 on a 16 KB device refuses a library whose segments are aligned to less. */
    private fun verifyAlignment(root: File) {
        val readelf = ndk.get().asFile.resolve("toolchains/llvm/prebuilt").listFiles()!!.first()
            .resolve("bin/llvm-readelf")
        val libs = root.walkTopDown().filter { it.extension == "so" }.toList()
        check(libs.isNotEmpty()) { "cargo ndk made no library in $root" }
        for (lib in libs) {
            val text = ByteArrayOutputStream().also { stream ->
                exec.exec {
                    commandLine(readelf.absolutePath, "-lW", lib.absolutePath)
                    standardOutput = stream
                }
            }.toString()
            val aligns = text.lines().filter { it.trimStart().startsWith("LOAD") }
                .map { it.trim().split(Regex("\\s+")).last().removePrefix("0x").toLong(16) }
            check(aligns.isNotEmpty() && aligns.all { it >= 0x4000 }) {
                "${lib.relativeTo(root)} is not aligned to 16 KB: ${aligns.map { "0x" + it.toString(16) }}"
            }
            logger.lifecycle("${lib.relativeTo(root)}: ${aligns.size} LOAD segments, aligned to 16 KB or more")
        }
    }
}

androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar { it.uppercase() }
        val isRelease = variant.buildType == "release"

        val logo = tasks.register<CopyLogo>("copyLogo$name") {
            this.logo.set(rootDir.resolve("../assets/logo-256.png"))
        }
        variant.sources.res?.addGeneratedSourceDirectory(logo, CopyLogo::outputDir)

        val cargo = tasks.register<CargoNdk>("cargoNdk$name") {
            release.set(isRelease)
            // arm64 is the phone. x86_64 is only for emulators on such computers, so a release has none.
            // -Pmystify.abi=arm64-v8a builds just that one, which takes half the time.
            abis.set(
                if (isRelease) listOf("arm64-v8a")
                else providers.gradleProperty("mystify.abi").orNull?.split(",") ?: listOf("arm64-v8a", "x86_64"),
            )
            // For debug builds only: -Pmystify.tone=true is a test tone in place of the app, and
            // -Pmystify.lab=true the app with an invented catalog. See crates/mystify-android/Cargo.toml.
            features.set(
                if (isRelease) emptyList()
                else listOf("tone", "lab").filter { providers.gradleProperty("mystify.$it").orNull == "true" },
            )
            jobs.set(providers.gradleProperty("mystify.cargoJobs"))
            workspace.set(rootDir.resolve(".."))
            ndk.set(androidComponents.sdkComponents.ndkDirectory)
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargo, CargoNdk::outputDir)
    }
}
