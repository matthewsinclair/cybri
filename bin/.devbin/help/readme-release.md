# bin/devbin readme-release

Write a cut's tag into the release words of README.md, as a derived: command of release.

## Usage

```
bin/devbin readme-release
```

`bin/devbin release` runs it at a cut's stamp step, as the `derived:` command of the `release:` block in `bin/.devbin/config.yaml`. The cut gives it its tag in `DEVBIN_RELEASE_TARGET_TAG`, eg `v0.1.0`. The cut then commits README.md with the stamp, so the release commit names its own release (hv's decision 158).

## What it changes

README.md must hold the release phrase once. The phrase is one of two forms:

| Form                                             | When                          |
| ------------------------------------------------ | ----------------------------- |
| `it has no release`                              | before the first release      |
| `its newest release is v<major>.<minor>.<patch>` | after a release, with its tag |

It writes `its newest release is <tag>` in place of the phrase, and changes nothing else. A letter or a digit straight after the words is not the phrase, eg `it has no releases`. A second run with the same tag gives the same file. So a cut that stops and runs again gets the same README.md.

It prints `README.md` on stdout, because the cut reads each line there as a path that the command wrote. It prints each other line on stderr.

## Exit codes

| Exit | Meaning                                                                                                 |
| ---- | ------------------------------------------------------------------------------------------------------- |
| 0    | README.md holds the phrase with the tag, and stdout names README.md                                     |
| 1    | README.md does not hold the phrase once: it says how many times it does                                 |
| 2    | it cannot run, eg it has no tag, the tag is not `v<major>.<minor>.<patch>`, or it cannot read README.md |

On exit 1 or 2, README.md does not change. The new text goes to a scratch file beside README.md, and a rename puts it in place.
