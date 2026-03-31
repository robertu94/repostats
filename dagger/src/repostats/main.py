import dagger
from dagger import dag, function, object_type, DefaultPath, CacheSharingMode
from typing import Annotated

@object_type
class Repostats:
    @function
    def build_binaries(self, source: Annotated[dagger.Directory, DefaultPath('/')]) -> dagger.Directory:
        """
        Builds the collector and web binaries using Rust.
        """
        apk = dag.cache_volume('apk')
        cargodeps = dag.cache_volume('cargodeps')
        cargocache = dag.cache_volume('cargocache')
        appcache = dag.cache_volume('appcache')
        return (
            dag.container()
            .from_("rust:1.94-alpine3.20")
            .with_mounted_cache('/var/cache/apk', apk, sharing=CacheSharingMode.LOCKED)
            .with_mounted_cache('/app/release/deps', cargodeps, sharing=CacheSharingMode.LOCKED)
            .with_mounted_cache('/var/cache/cargo', cargocache, sharing=CacheSharingMode.LOCKED)
            .with_mounted_cache('/usr/src/repostats/target', appcache, sharing=CacheSharingMode.LOCKED)
            .with_exec(["apk", "add", "libgcc", "openssl-dev", "openssl", "sqlite-libs", "ca-certificates", "tzdata"])
            .with_directory("/usr/src/repostats", source)
            .with_workdir("/usr/src/repostats")
            .with_mounted_cache('/usr/src/repostats/target', appcache, sharing=CacheSharingMode.LOCKED)
            .with_exec(["cargo", "build", "--release"])
            .with_exec(["cp", "target/release", "app_release"])
            .directory("app_release")
        )

    @function
    def runtime_base(self) -> dagger.Container:
        """
        Creates the base runtime container with necessary libraries.
        """
        apk = dag.cache_volume('apk')
        return (
            dag.container()
            .from_("alpine:3.20")
            .with_mounted_cache('/var/cache/apk', apk, sharing=CacheSharingMode.LOCKED)
            .with_exec(["apk", "add", "libgcc", "openssl", "sqlite-libs", "ca-certificates", "tzdata"])
            .with_workdir("/app")
        )

    @function
    def collector(self, source: Annotated[dagger.Directory, DefaultPath('/')]) -> dagger.Container:
        """
        Returns a container configured to run the repostats-collector.
        """
        bin_dir = self.build_binaries(source)

        return (
            self.runtime_base()
            .with_file("/app/repostats-collector", bin_dir.file("repostats-collector"))
            .with_file("/app/config.json", source.file("config_example.json"))
            .with_entrypoint(["./repostats-collector"])
        )

    @function
    def web(self, source: Annotated[dagger.Directory,DefaultPath("/")]) -> dagger.Container:
        """
        Returns a container configured to run the repostats-web server.
        """
        bin_dir = self.build_binaries(source)

        return (
            self.runtime_base()
            .with_file("/app/repostats-web", bin_dir.file("repostats-web"))
            .with_mounted_directory("/app/static", source.directory("static"))
            .with_file("/app/config.json", source.file("config_example.json"))
            .with_exposed_port(3000)
            .with_entrypoint(["./repostats-web"])
        )
