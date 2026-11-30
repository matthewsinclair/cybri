# Agentic build worker pool: hosting and image design

Date: 27 November 2026. Prices checked on this date. Verify live prices before committing.

## Purpose and requirements

An elastic pool of N identically configured Linux workers for an agentic software engineering system. A remote LLM/controller assigns compile, test, package and assemble tasks through a daemon on each worker. Workers do not run inference, training or data science workloads. No GPUs.

Working assumptions:

- UK/EU is the operating region. Interactive latency is not a requirement.
- Workers run during development sessions and are removed afterwards.
- Waiting a few minutes for workers to provision at session start is acceptable.
- Starting benchmark size is about 8 vCPU and 32GB RAM per worker with modest scratch disk. Real sizing comes from measured builds.
- Every worker runs the same versioned Standard Operating Environment (SOE).
- Price/performance matters more than VMs versus containers.

## Recommendation

**Start with AWS EC2 in an Auto Scaling group in eu-west-2 (London), minimum capacity zero, bounded maximum.** Set desired capacity to N at session start and back to zero at session end. Validate on On-Demand, then move retryable work to Spot once interruption handling is proven.

**Build the worker image from a Nix flake**, so the SOE is pinned and identical wherever it runs, and the same definition can later target a dedicated host.

**Add a dedicated box (eg Hetzner AX42) only when measured utilisation justifies paying for idle hours.** The break-even is set out below. For session-based use it is unlikely at first.

This replaces an earlier draft that recommended a dedicated baseline. That draft implicitly assumed sustained utilisation. With session-based use, an always-on box spends most of the month idle.

## What decides it: worker-hours and utilisation

Budget in worker-hours, not personal working hours:

```text
worker-hours = workers x session hours x sessions

monthly cost ~ worker-hours x effective hourly rate
             + storage, caches, artefacts, IPv4, data transfer
             + retained infrastructure
```

Current reference rates for one 8 vCPU / 32GB worker:

| Option | Rate |
|---|---|
| AWS m7i.2xlarge Spot, eu-west-2 | $0.1528/hr |
| AWS m7i.2xlarge On-Demand, eu-west-2 | $0.4662/hr |
| Hetzner AX42-1 dedicated (16 threads, 64GB, roughly two workers of capacity) | $117.10/month (€97.30) + setup |

Worked example: 4 workers x 6 hours x 20 days = 480 worker-hours/month.

| Option | Compute cost for 480 worker-hours |
|---|---|
| Spot | ~$73 |
| On-Demand | ~$224 |
| Dedicated (needs two AX42s to cover 4 concurrent workers) | ~$234, idle 84% of the time |

Break-even for one AX42 (about 1,460 worker-hours of capacity per month):

- Against Spot: ~766 worker-hours, about 52% utilisation.
- Against On-Demand: ~251 worker-hours, about 17% utilisation.

Caveats on this arithmetic:

- An AWS vCPU is a hyperthread, so 8 vCPU is 4 physical cores. The AX42's Ryzen cores may be faster per thread than m7i. Compare cost per successful build, not cost per vCPU-hour.
- AWS adds EBS, public IPv4 and egress charges. Hetzner dedicated includes disk and traffic.
- Effective cost includes boot time, idle time within sessions, retries and interrupted work.

## Assumptions worth challenging

1. **Ephemeral workers start with cold caches.** In a zero-to-N pool, every session's workers start empty. Without a remote cache, every session pays full dependency fetch and compile time. This is the main hidden cost of the elastic design, and the main argument for a dedicated box later. A remote cache belongs in phase one, not "where measured".
2. **32GB per worker needs evidence.** Measure peak RSS of a real build first. Rust linking may need it. Most Elixir builds will not.
3. **"N separate VMs" is right for elastic use, wrong for high utilisation.** If the pool ever runs most of the day, one large box sliced into microVMs with shared caches beats N separate instances.
4. **The daemon is the security boundary.** It runs model-directed commands. A fresh workspace per job is hygiene, not isolation. See the security section.
5. **An identical image is not reproducibility.** Consistent tooling still needs controlled inputs. Nix's lock file covers the toolchain. Project lock files cover dependencies.

## Hosting options

| Option | Price | Fit |
|---|---|---|
| AWS EC2 Auto Scaling, eu-west-2 | Spot $0.1528/hr, On-Demand $0.4662/hr (m7i.2xlarge) | Primary choice for session-based use |
| Hetzner dedicated AX42-1 | €97.30/month + €49 setup | Baseline once utilisation is high. 8 cores/16 threads, 64GB DDR5 ECC, 2 x 512GB NVMe |
| E2B / Daytona managed sandboxes | $0.0504 per vCPU-hour + $0.0162 per GiB-hour, per second | Prototyping the daemon protocol with zero ops. ~$0.92/hr at 8 vCPU / 32GB |
| Fly.io performance-16x, 32GB | $0.7333/hr | Not competitive here |
| Hetzner Cloud | CCX/CPX up 113-175% since June 2026; new server creation restricted since 26 June 2026 | Avoid for now |
| Hostinger VPS KVM 8 (UK or EU) | $25.99/month on a 24-month term paid upfront ($623.76), renews at $49.99/month | Not for the elastic pool: no hourly billing, and CPU credits throttle long full-load use. Worth a measure as the remote cache, or as a small fixed test fleet. See below |

### Hostinger VPS (checked 30 November 2026)

Prices are from the USD pricing page, for a 24-month term paid upfront, before tax. Terms of 1 and 12 months exist and cost more each month; the page did not show their prices.

| Plan  | vCPU | RAM  | NVMe  | Traffic | Price (24-month term) | Renews at    |
| ----- | ---- | ---- | ----- | ------- | --------------------- | ------------ |
| KVM 1 | 1    | 4GB  | 50GB  | 4TB     | $6.49/month           | $11.99/month |
| KVM 2 | 2    | 8GB  | 100GB | 8TB     | $8.79/month           | $14.99/month |
| KVM 4 | 4    | 16GB | 200GB | 16TB    | $12.99/month          | $28.99/month |
| KVM 8 | 8    | 32GB | 400GB | 32TB    | $25.99/month          | $49.99/month |

What matters for build workers:

- **CPU credits.** The vCPUs share physical hosts. Each plan has a baseline of 60% of its vCPUs: use above it spends credits, and use below it earns them. A full balance gives about three hours of 100% use on all vCPUs. With no credits left, a KVM 8 is held to 30% of its vCPUs (KVM 1: 40%) until its balance is back at 20% of the maximum. A second support article says 5% to 20% instead, and the credit article's own formula uses a 30% baseline, so these numbers are not certain. A separate limit throttles "sustained high CPU usage for a long period", with no published threshold. So a KVM 8 sustains about 4.8 vCPUs over a long session, and bursts to 8 for up to about three hours.
- **Billing.** Every term is paid upfront. There is no hourly billing, so a worker cannot scale to zero: an idle worker is paid for, as with a dedicated box. A 30-day money-back guarantee applies.
- **Locations.** VPS plans run in the UK, France, Germany, and Lithuania in Europe. A VPS stays in the data centre where it was set up.
- **API.** The public API can buy a VPS and manage it (`POST /api/vps/v1/virtual-machines`, with a plan, a data centre, an OS template, and an SSH key), and a CLI, SDKs, and a Terraform provider exist. This comes from Hostinger's MCP server and Coolify's docs; the API reference itself was not read. Each purchase starts a prepaid term.
- **Hardware.** AMD EPYC, NVMe, 1 Gbps, one dedicated IPv4, and free weekly backups. The page shows no setup fee.

The arithmetic against the rates above, for one KVM 8 as one 8 vCPU / 32GB worker (730 hours a month):

- Break-even against Spot: about 170 worker-hours a month (23%) at $25.99, and about 327 (45%) at the renewal price.
- Break-even against On-Demand: about 56 worker-hours a month (8%) at $25.99, and about 107 (15%) at the renewal price.
- The worked example (480 worker-hours, 4 workers): four KVM 8 cost about $104 a month at $25.99 and about $200 at the renewal price, against ~$73 on Spot and ~$224 On-Demand. This is before the credit limit, and it needs about $2,495 upfront for four 24-month terms.
- Against the AX42: two KVM 8 (16 vCPU, 64GB) cost about $52 a month at $25.99 and about $100 at the renewal price, against €97.30 for 16 dedicated threads with no credit limit.

The fit:

- **The elastic pool: no.** Prepaid terms pay for idle hours, and the credit limit can cut a worker to 30% in a long full-load session. At the renewal price, the AX42 gives dedicated threads for about the same money.
- **The remote cache: worth a measure.** This note puts a remote cache in phase one. A cache host uses little CPU, so the credits matter less. A KVM 4 in the UK gives 200GB NVMe and 16TB of traffic for $12.99 a month.
- **A small fixed test fleet: possible.** For a cybrid test on remote hosts, two KVM 8 on a 1-month term are cheap, if the credits last the test. Measure the credit balance during one real build first.

## Worker lifecycle on AWS

1. Build a versioned machine image (AMI) from the Nix flake: OS, worker daemon, Nix configuration.
2. At session start, set the Auto Scaling group's desired capacity to N.
3. Each worker boots, authenticates and registers its capabilities and SOE version with the controller.
4. The controller assigns jobs through a queue or task protocol using leases (see below).
5. Each job runs in a fresh workspace and streams progress, logs and results.
6. Upload durable artefacts before acknowledging success.
7. At session end, stop assigning work, let running jobs finish within a deadline, then set desired capacity to zero.
8. Instances terminate and their disposable root volumes are removed.

Reduce desired capacity rather than terminating instances by hand. If the group still wants N workers, it launches replacements.

Backstops: an idle or session timeout that drives desired capacity to zero, and a hard maximum on group size.

### Leases and idempotency

Treat any worker as able to vanish mid-job.

- A job is leased to a worker for a bounded time and renewed by heartbeat. An expired lease returns the job to the queue.
- A job is complete only when its result record and artefacts are durably written. Key both on job ID so a retry overwrites rather than duplicates.
- Jobs with external side effects (publishing a package, pushing a tag) run outside the retryable pool, or behind an idempotency key.

## On-Demand versus Spot

"Workers used on demand" describes the usage pattern. It does not require the On-Demand purchasing option.

| Purchasing option | Benefit | Trade-off | Use |
|---|---|---|---|
| On-Demand | No reclamation | About 3x the Spot price for m7i.2xlarge in London today | Validation; interruption-sensitive tasks |
| Spot | Discounted spare capacity | Capacity varies; workers can be reclaimed mid-task | Retryable builds and tests |

AWS advertises Spot discounts of up to 90%. That is a ceiling, not a budgeting figure. Today's London figure for m7i.2xlarge is about 67%.

Spot interruption notices arrive about two minutes before reclamation, on a best-effort basis. Correctness must not depend on them. Leases and durable results handle it.

Allow several compatible instance types and availability zones (eg m7i, m7a, m6i at the same size) so Spot capacity is easier to find. Keep the SOE identical while hardware varies. Pin CPU architecture and any instruction-set requirements that affect build or test correctness.

Auto Scaling supports mixed On-Demand/Spot groups, and the `price-capacity-optimized` allocation strategy weighs Spot price against available capacity. Set the On-Demand/Spot mix explicitly. An all-Spot group does not fall back to On-Demand on its own.

## Choosing the execution layer

| Option | Appropriate when |
|---|---|
| EC2 plus the worker daemon | The controller issues commands or runs a sequence of operations within a worker session |
| AWS Batch on EC2 | Work is bounded queued jobs and managed scheduling, retries and placement help. No Batch service charge; compute and storage are billed. Scales EC2 to zero |
| ECS on EC2 | Workers or jobs are containerised and managed placement helps |
| Fargate | Jobs fit its restrictions. It does not support privileged containers or mounting the host Docker socket, which breaks some build and integration-test workflows |

Start with EC2 plus the daemon. Add orchestration when its scheduling features earn their complexity.

## Security

The daemon executes commands chosen by a model. Design as if a job is hostile.

- **Instance credentials.** On EC2, any process on the instance can query the instance metadata service for the instance role's credentials. Give the role the minimum (eg write to one artefact prefix, read the cache bucket). Require IMDSv2. Consider blocking metadata access from job processes with a host firewall rule, leaving it reachable only to the daemon user. (From my general knowledge of EC2, not re-checked for this note.)
- **No secrets on workers.** Publishing and deployment run outside the pool.
- **Egress allowlist.** Package registries, the cache, the artefact store and the controller. Nothing else.
- **Rebuild, don't repair.** Workers are never patched in place. A new SOE means a new AMI.
- **Per-job isolation within a worker.** Run each job as a fresh unprivileged user or in a container or sandbox, so one job cannot tamper with the next on the same worker.

## Storage, caching and reproducibility

Workers are disposable. Source control, artefacts and important state live elsewhere.

- Local disk: workspaces, temporary files, expendable caches.
- Durable storage (S3): logs, test reports, build artefacts, run records.
- Remote caches (S3-backed) from phase one, given cold starts:
  - Nix binary cache for toolchains. Nix can use an S3 bucket as a binary cache directly.
  - sccache with an S3 backend for Rust.
  - Dependency and `_build` tarballs for Elixir, keyed on the hash of `mix.lock` plus SOE version.
- Identify every run by source revision, SOE version and task parameters.
- Keep a clean workspace boundary between jobs.

Terminating a worker removes its root volume. Retained volumes, snapshots, buckets and IPv4 addresses keep billing after compute is gone.

## The Nix image in detail

### What Nix gives you

The SOE becomes a pinned, content-addressed description rather than a configured machine. `flake.lock` pins nixpkgs and every other input to exact revisions, so the same flake gives the same toolchain on an AWS worker, a future dedicated host, your laptop and CI. It also gives you a free SOE version: the flake's git revision.

### Three layers

They change at different rates and for different reasons, so keep them separate.

1. **Worker layer.** One NixOS module: the daemon as a systemd service, an unprivileged user, Nix settings, firewall. Built into an AMI now, reusable as a microVM guest later.
2. **Target layer.** Small per-platform modules: `targets/aws.nix` now, `hosts/<name>/` for a dedicated box later.
3. **Project layer.** Each repository's own `flake.nix` defines its toolchain as a `devShell`. Workers do not bake these in. They fetch them from the binary cache on demand.

The project layer is the key design choice. The image stays small and generic, and each project's toolchain is defined once, in its own repo, used by humans, CI and the agent alike.

### Repository layout

```
swarm/
  flake.nix
  flake.lock
  modules/
    worker.nix         # the worker layer (single definition)
  targets/
    aws.nix            # AWS-specific settings
  hosts/               # later: dedicated host(s)
  daemon/              # the task daemon (Rust or Elixir)
```

### `flake.nix`

```nix
{
  inputs = {
    # Pin to the current stable NixOS release
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
  };

  outputs = { self, nixpkgs, ... }: {
    nixosModules.worker = ./modules/worker.nix;

    nixosConfigurations.worker-aws = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      specialArgs = { inherit self; };
      modules = [
        self.nixosModules.worker
        ./targets/aws.nix
      ];
    };
  };
}
```

### `modules/worker.nix` (illustrative)

```nix
{ self, pkgs, ... }:
let
  taskd = pkgs.callPackage ../daemon { };
  # SOE version derived from the flake, never hand-maintained
  soeVersion = self.shortRev or "dirty";
in
{
  users.users.worker = {
    isNormalUser = true;
    home = "/var/lib/worker";
  };

  nix.settings.experimental-features = [ "nix-command" "flakes" ];

  systemd.services.taskd = {
    description = "Agent task daemon";
    wantedBy = [ "multi-user.target" ];
    after = [ "network-online.target" ];
    environment.SOE_VERSION = soeVersion;
    serviceConfig = {
      User = "worker";
      ExecStart = "${taskd}/bin/taskd";
      Restart = "always";
      NoNewPrivileges = true;
      ProtectSystem = "strict";
      ReadWritePaths = [ "/var/lib/worker" ];
      PrivateTmp = true;
    };
  };

  networking.firewall.enable = true;
}
```

### `targets/aws.nix` (illustrative)

```nix
{ ... }:
{
  nix.settings = {
    # Own cache first, then the public one
    substituters = [
      "s3://swarm-nix-cache?region=eu-west-2"
      "https://cache.nixos.org"
    ];
    trusted-public-keys = [
      "swarm-nix-cache:REPLACE_ME"
      "cache.nixos.org-1:REPLACE_FROM_NIXOS_MANUAL"
    ];
  };
}
```

These are sketches, not tested code. Check option names and cache URL syntax against the versions you pin.

### Building the AMI

Since NixOS 25.05, `nixos-rebuild build-image` builds platform images directly from a configuration, replacing nixos-generators:

```zsh
nixos-rebuild build-image --image-variant amazon --flake .#worker-aws
```

That produces a disk image. nixpkgs ships helper scripts under `nixos/maintainers/scripts/ec2` for uploading and registering it as an AMI. Point the Auto Scaling group's launch template at the new AMI to roll out a new SOE. Workers launched afterwards pick it up, and no worker is patched in place.

A slower alternative is to boot a stock NixOS AMI and apply the flake at boot. A prebuilt AMI boots faster and fails earlier, at build time rather than on a worker.

### How a job runs

1. The controller leases a job to a worker: repo URL, commit SHA, command, job ID.
2. The daemon checks out the commit into a fresh workspace.
3. It restores caches from S3, then runs the command inside the project's pinned toolchain:

   ```zsh
   nix develop "git+https://git.example.com/acme/app?rev=${sha}#ci" --command mix test
   ```

4. It streams logs, uploads artefacts and the result record keyed on job ID, saves caches, then wipes the workspace.

### Binary cache

Build each project's `devShell` closure once (eg in CI when `flake.lock` changes) and push it to the S3 cache. Workers then download prebuilt toolchains instead of compiling them, which matters more in a zero-to-N pool where every worker starts empty.

### Later: a dedicated host with microVMs

If utilisation passes break-even, the same worker module runs as microVM guests on a dedicated NixOS host:

- Install the host from the Hetzner rescue system with nixos-anywhere, which uses disko for partitioning (including RAID1 across both NVMe drives).
- Declare guests with microvm.nix. Use cloud-hypervisor, not Firecracker: microvm.nix lists Firecracker as having no 9p or virtiofs shares, so it cannot mount the host's `/nix/store`.
- Share the host store read-only. The guest boot image shrinks drastically, and every guest reuses toolchains already on the host.
- Local caches stay warm between sessions. That is the dedicated box's real advantage over the elastic pool, beyond hourly price.

### What Nix does not solve

- **Incremental build caches.** Nix pins toolchains. It does not cache `_build/`, `deps/` or `target/`. See the caching section.
- **Secrets.** Keep them off workers.
- **Network-fetching package managers.** Hex, Cargo and npm fetch during builds. Let them run inside the `devShell` under the egress allowlist rather than converting every dependency to a Nix derivation.
- **macOS parity.** A `devShell` works on macOS. The worker and host layers are Linux-only.

### The sceptic's case

Nix has a steep learning curve, poor error messages and a small hiring pool. A Packer-built AMI from a shell provisioning script gets perhaps 80% of the benefit with familiar tooling. The counter-argument: one pinned definition across AWS, a future dedicated host and laptops is exactly what Nix is for, and the SOE version falls out of the flake revision for free. If you use Nix, keep it to environments and machines. Don't Nix-package the applications at first.

## Validation plan

| Step | Work | Size |
|---|---|---|
| 1 | Project `devShell`s for one or two real repos; measure peak build RAM and CPU | S |
| 2 | Worker module and stub daemon, tested locally with `nixos-rebuild build-vm` | M |
| 3 | AMI build, Auto Scaling group (min 0), two On-Demand workers; validate registration, leasing, clean workspaces, result upload and scale-to-zero | M |
| 4 | Kill a worker mid-job; confirm the lease expires, the retry succeeds and no duplicate results or side effects appear | S |
| 5 | S3 caches (Nix, sccache, Elixir); benchmark representative builds cold and warm | M |
| 6 | Same workload on mixed-type Spot; measure interruption rate | S |
| 7 | Compare cost per successful run, elapsed time and operational effort; choose worker size, concurrency and purchasing mix | S |
| 8 | Only if utilisation passes break-even: dedicated host with microVMs | L |

The target architecture is a zero-to-N disposable worker pool built from one Nix-defined SOE, with durable results and a controller that tolerates losing a worker at any moment.

## Sources

- AWS m7i.2xlarge pricing, eu-west-2 (DoiT): https://www.doit.com/compute/spot/eu-west-2/m7i.2xlarge
- EC2 Spot pricing: https://aws.amazon.com/ec2/spot/pricing/
- Spot interruption notices: https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/spot-instance-termination-notices.html
- Auto Scaling mixed purchasing options: https://docs.aws.amazon.com/autoscaling/ec2/userguide/ec2-auto-scaling-mixed-instances-groups.html
- Auto Scaling allocation strategies: https://docs.aws.amazon.com/autoscaling/ec2/userguide/allocation-strategies.html
- AWS Batch pricing: https://aws.amazon.com/batch/pricing/
- Fargate FAQs: https://aws.amazon.com/fargate/faqs/
- Hetzner price adjustment page: https://docs.hetzner.com/general/infrastructure-and-availability/price-adjustment/
- Hetzner June 2026 increases (privatedevops): https://privatedevops.com/news/hetzner-june-2026-cloud-price-increase-what-to-do
- Hetzner availability (Better Stack review): https://betterstack.com/community/guides/web-servers/hetzner-cloud-review/
- Hetzner Cloud billing FAQ: https://docs.hetzner.com/cloud/billing/faq/
- Hetzner AX42 press release: https://www.hetzner.com/pressroom/new-ax42
- Sandbox pricing (Upstash): https://upstash.com/blog/ai-sandbox-pricing-active-cpu-vs-wall-clock
- Fly.io 2026 pricing update: https://fly.io/pricing-update/
- Hostinger VPS pricing: https://www.hostinger.com/pricing/vps-hosting
- Hostinger CPU use limit for VPS: https://www.hostinger.com/support/6899741-what-is-the-cpu-use-limit-for-vps
- Hostinger CPU credits on VPS: https://www.hostinger.com/support/?p=19381
- Hostinger server locations: https://www.hostinger.com/support/1583267-where-are-your-servers-located
- Hostinger API: https://developers.hostinger.com/
- Hostinger API MCP server: https://github.com/hostinger/api-mcp-server
- Coolify, buying a Hostinger VPS through its API: https://coolify.io/docs/api/endpoints/hostinger/create-hostinger-server
- `nixos-rebuild build-image` docs: https://nixos.org/manual/nixpkgs/unstable/#sec-image-nixos-rebuild-build-image
- nixpkgs EC2 scripts: https://github.com/NixOS/nixpkgs/tree/master/nixos/maintainers/scripts/ec2
- microvm.nix: https://github.com/microvm-nix/microvm.nix
- microvm.nix shares: https://astro.github.io/microvm.nix/shares.html
- nixos-anywhere: https://github.com/nix-community/nixos-anywhere
