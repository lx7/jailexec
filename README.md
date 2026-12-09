Design goals:

- Small and auditable
- Isolate a single program
- OpenRC and AppArmor compatibility
- Run from a subset of the host's filesystem
- Deployable as part of an immutable system
- Run as a prefix command `jailexec --ro /path -- myapp`


