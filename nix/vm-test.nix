{ pkgs, jailexec }:

let
  tests = jailexec.overrideAttrs {
    pname = "jailexec-tests";
    buildPhase = "cargo test --offline --no-run";
    doCheck = false;
    installPhase = ''
      install -D "$(find target/debug/deps -type f -executable -name 'cli-*')" $out/bin/jailexec-tests
    '';
  };
in
pkgs.testers.runNixOSTest {
  name = "jailexec";

  nodes.machine = {
    security.apparmor.enable = true;
    boot.kernel.sysctl."user.max_user_namespaces" = 0;
  };

  testScript = ''
    machine.wait_for_unit("multi-user.target")

    with subtest("kernel requirements match"):
        machine.succeed("grep -qx Y /sys/module/apparmor/parameters/enabled")
        machine.succeed("test $(stat -fc %T /sys/fs/cgroup) = cgroup2fs")
        machine.fail("unshare --user true")

    with subtest("run tests as root"):
        print(machine.succeed(
            "JAILEXEC=${jailexec}/bin/jailexec "
            "JAILEXEC_BUSYBOX=${pkgs.pkgsStatic.busybox}/bin/busybox "
            "${tests}/bin/jailexec-tests --include-ignored"
        ))
  '';
}
