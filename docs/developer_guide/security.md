# Security and validation

Use a credential-free development environment. Retain the inherited security audit tooling, dependency locks and network isolation tests. Xi release signing, artifact provenance verification and distribution policies will be established in M1; upstream publishing identities are not Xi identities. See [Xi release policy](releases.md) and [security policy](../../SECURITY.md).

The following inherited runtime security design and limitations are retained for review; they are not verified Xi security guarantees.

## Security runtime

This section defines the runtime threat model and security requirements for XiTrading. Use it to assess
vulnerabilities, plan hardening, and review changes at a runtime trust boundary.

### Scope

This model covers code that can affect a running backtest, sandbox, or live node:

- Trading, risk, execution, portfolio, and live-system components.
- Venue, broker, data, blockchain, and storage adapters.
- Network transports, protocol parsers, serialization, and cryptographic operations.
- Database, event-store, data-catalog, local-file, and object-store access.
- Rust, PyO3, C FFI, and plug-in boundaries.
- Configuration, credentials, logs, errors, and other diagnostic output.

The protected assets are:

- Authority to submit, modify, and cancel orders or blockchain transactions.
- Capital, positions, balances, and the controls that limit their exposure.
- API credentials, private keys, session tokens, signatures, and other authentication material.
- Order, fill, position, account, and reconciliation state.
- Confidential user data, stored market data, and proprietary strategy inputs.
- Availability of live execution, recovery, and risk controls.

### Trust model

| Subject                                 | Trust assumption                                                                | Security boundary                                                                                        |
| --------------------------------------- | ------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| Operator and deployment                 | Trusted to select code, configuration, endpoints, and credentials.              | Unsafe defaults, unintended credential disclosure, and environment confusion remain in scope.            |
| Strategies and Python application       | Trusted but fallible code in the node process.                                  | The process does not isolate a strategy from its own credentials, state, or execution authority.         |
| Native plug-ins                         | Trusted if a deployment loads them with the host's process privileges.          | Manifest checks cover declared ABI, schema, strings, and precision. They do not sandbox the plug-in.     |
| Venue, broker, and data peers           | Trusted only for the service identity and authority configured by the operator. | Their messages, timing, ordering, text, and numeric fields are untrusted inputs.                         |
| `BlockchainExecutionClient` RPC sources | One endpoint is authoritative, and two independent endpoints verify decisions.  | One source cannot authorize signing, rebroadcast, or a durable transition for this client.               |
| External message-bus publisher          | Untrusted unless authorized for the published data class and account scope.     | Registration gates normal republishing. It does not authenticate a publisher or grant account authority. |
| Network                                 | Untrusted, including when TLS protects confidentiality and integrity.           | An attacker can delay or drop traffic or divert a connection attempt. Application retries are separate.  |
| Persistent storage                      | An operator trust root for access control and durability.                       | Stored values can still be malformed, stale, incomplete, or incompatible.                                |
| Rust, PyO3, and C callers               | Safe Rust and typed Python calls follow their language contracts.               | Unsafe Rust and C callers must satisfy explicit memory, ownership, and lifetime requirements.            |

A malicious operator, strategy, Python application, native plug-in, or local process running as the same
operating-system user is outside the isolation model. Safe and fallible interfaces must reject invalid use
without exposing secrets beyond the caller's authority. Memory safety at an unsafe or C FFI boundary still
depends on the caller satisfying its documented contract.

A compromised venue or storage service can lie about its own state or withhold data. XiTrading cannot
establish the economic truth that such a service conceals. Its inputs must still remain within the parsing,
memory-safety, resource, state-transition, and diagnostic boundaries defined below.

### Security invariants

#### Execution authority and capital

- **Command authority**: Lower-trust input can create, modify, cancel, or retry a live command only through
  an authorized execution path.
- **Risk controls**: Submit and modify commands must pass configured validation and risk checks before
  reaching a client.
- **Narrower authority**: A recovery or administrative path must define and test its permitted transitions.
- **Reduce-only orders**: The execution client must encode an enforceable equivalent of `reduce_only=true`
  or reject the order. A risk bypass must not remove this restriction.
- **Safe retries**: Retry state changes only when the protocol guarantees safety for the full window.
- **Uncertain delivery**: A timeout, disconnect, or lost response after a write may have started does not
  prove delivery failed.
- **Pre-write failure**: A proven pre-write failure keeps its documented local outcome.
- **Unknown outcomes**: A local terminal result after documented retry or missing-order checks never implies
  venue confirmation.
- **Missing venue evidence**: Never confirms a rejection, cancellation, fill, or flat position.
- **Cancellation evidence**: An event alone may not distinguish local resolution from a venue cancellation.
- **Cancellation records**: Consumers that need this distinction must preserve reconciliation inputs and
  operational logs.
- **Identity binding**: Bind order, account, client, venue, and strategy identities to each command and event.
  Untrusted identifiers cannot select another account or client.
- **Startup identity compatibility**: Missing or conflicting cached client origins can warn and reconcile
  under documented compatibility rules.
- **Origin preservation**: Preserve an existing origin. Never apply the compatibility exception to a new
  command.
- **Recovery**: Preserve command and trade identities. Missing or incomplete local state must not cause a
  state-changing command to replay.
- **Duplicate fills**: With a retained trade ID, a repeat cannot add quantity. A price correction can restate
  economics without quantity.
- **Lost fill evidence**: Without retained state and venue history, prior quantity application is unknown.
- **Startup barrier**: With startup reconciliation enabled, an unresolved in-scope explicit position report
  must prevent actors and strategies from starting.
- **Environment selection**: Configuration, examples, and tests must select node mode and venue environment
  separately and explicitly.
- **Execution examples**: Examples intended to simulate execution must use non-live routing. A live-data tool
  must not build an execution client or state-changing path.

The [execution policies](../concepts/execution/policies.md) define command outcomes, retry safety,
persistence timing, and reconciliation authority in detail.

#### Credentials and cryptography

- **Diagnostic output**: Never expose secret material. Redact credential identity by default; use a masked
  API key only when operational correlation requires it.
- **Diagnostic surfaces**: Apply this policy to logs, errors, `Debug`, `Display`, Python representations,
  metrics, and serialized diagnostics.
- **Diagnostic URLs**: Show only a public origin; omit user information, paths, queries, and fragments. Redact
  a sensitive origin fully.
- **Wire authentication**: Requests can carry the authentication required by the protocol.
- **Secret lifetime**: Use a redacting, zeroizing owner where supported. Expose plaintext only to its consumer
  and avoid unnecessary copies.
- **Signing input**: Sign the exact canonical bytes required by the protocol. These can include the method,
  path, query, headers, body, time, nonce, domain, and network identity.
- **Signing normalization**: Protocol normalization must not change the signed meaning.
- **Replay protection**: Apply protocol-specific nonce, time, expiry, and request-identity rules. Generate
  security-sensitive randomness with a cryptographically secure source.
- **Fail-closed behavior**: Authentication, signature and certificate verification, and key parsing must fail
  closed without an unauthenticated fallback.
- **Redirects**: Requests carrying credentials or signed payloads must reject redirects. Errors must omit
  user information, paths, queries, and fragments.
- **Blockchain verification**: Each authorizing read must pass its rule across all three sources. The rule can
  require unanimity or a documented conservative aggregation.
- **Signed transactions**: Only the authoritative endpoint can receive signed transaction bytes.
- **Signer ownership**: One live `BlockchainExecutionClient` at a time owns the signing key.
- **Signer restore**: A restored database can resume only after the original deployment is offline.
- **Restore identity**: A restored database needs the original deployment ID and complete key inventory.
  Never share the signer with another database copy.
- **Test vectors**: Preserve deterministic vectors where signatures are deterministic and verification vectors
  where valid signatures can vary.

The [adapter credential policy](adapters.md#credentials-and-secret-handling) defines the shared secret types,
redaction rules, and transport requirements.

#### Network and protocol input

- **Protected transport**: Across every untrusted hop, sensitive traffic must authenticate the peer and
  protect confidentiality and integrity.
- **Sensitive traffic**: Includes credentials, signatures, private account data, and live commands.
- **Plaintext transport**: Use only behind a boundary that supplies the missing protections.
- **Loopback exception**: A canonical loopback URL is allowed only for a direct connection to a trusted local
  listener.
- **Transport availability**: No transport boundary guarantees availability.
- **Untrusted input**: Treat every remote byte and field as untrusted.
- **Invalid input**: Parsers, decoders, decompressors, and state machines must reject invalid records or
  transitions without panic, undefined behavior, or partial application.
- **Sibling records**: Preserve independent valid records after rejecting one. Emit a valid fill even when
  its sibling order classification is unknown.
- **Resource budgets**: Bound messages, frames, bodies, decompression, queues, retries, history, and work.
  Count bytes when size varies and define safe exhaustion behavior.
- **Exhaustion**: Never silently lose a required state transition or let replenishing input monopolize the
  runtime.
- **Reconnect authentication**: Invalidate the old session. Buffered authenticated messages must wait for
  the new session or fail without sending.
- **Reconnect replay**: Subscription intent can survive reconnect. Adapters must choose command send semantics
  that do not replay uncertain delivery.
- **Deferred commands**: A command whose write never started can make its first send after reauthentication.
  Frames bound to a retired connection epoch must not replay.
- **Remote text**: Bound text sent to strategies, logs, metrics, or terminals. Exclude control characters,
  markup, secrets, and false local reason codes.
- **Endpoint selection**: Operator endpoints and proxies are trusted. Remote data needs an explicit,
  constrained capability to select a URL, proxy, local service, or file path.
- **External publishers**: Authorize message-bus publishers for the data class and account scope they can
  update. Registration and successful decoding do not establish authority.

See [Networking](../concepts/networking.md) for transport behavior and
[bounded resource use](design_principles.md#bounded-resource-use) for overload requirements. The
[blockchain execution contract](../integrations/blockchain.md#execution) defines its three-source trust model,
and [external egress and ingress](../concepts/message_bus.md#external-egress-and-ingress) defines the external
message-bus wire boundary.

#### Databases, files, and object storage

- **SQL scalars**: Encode untrusted values with bound parameters or a typed form that cannot alter syntax.
- **SQL expressions**: A caller-authored expression grants that caller SQL authority. Lower-trust text must
  not reach it.
- **SQL identifiers**: Use a closed set or dialect-correct validation and quoting.
- **Database permissions**: Grant roles and credentials only the access their lifecycle needs. Preserve those
  grants through initialization, migration, operation, and teardown.
- **Path containment**: For operations confined to a configured base, normalize lower-trust paths and keys,
  then reject any result outside that base.
- **Explicit files**: An API that accepts caller-selected query files grants that trusted caller path-selection
  authority.
- **Path escapes**: Within contained operations, reject encoded traversal and symlink or scheme escapes after
  normalization.
- **Loaded data**: Validate type, size, schema, version, and identity before mutation.
- **Partial records**: Invalid or partial data cannot become a complete order, fill, position, catalog, or
  recovery record.
- **Durability**: Never report a failed write, migration, or transaction as committed. Distinguish durable
  evidence from queued or in-memory state.
- **Blockchain intent**: Before broadcast, `BlockchainExecutionClient` persists the intent, nonce,
  authenticated payload, and local hash in contract order.
- **Blockchain broadcast record**: `BlockchainExecutionClient` must persist the attempt before sending.
  An asynchronous cache write is insufficient.
- **Storage diagnostics**: Displayed URLs, connection strings, errors, and diagnostics must redact passwords,
  tokens, credential identity, paths, and query parameters.
- **Storage connections**: The connection API can receive the real credential-bearing value.
- **Destructive targets**: Resolve the exact target before deletion or replacement. Reject empty values, root
  paths, unresolved variables, and unvalidated prefixes.

#### Native and language boundaries

- **Unsafe Rust**: State and preserve every memory- and thread-safety invariant. An assertion alone cannot
  make untrusted input satisfy an unsafe precondition.
- **C FFI**: Preserve layout, allocation provenance, ownership, alignment, lifetime, and exactly-once release.
  Panics must not unwind across `extern "C"`.
- **PyO3**: Convert invalid input and operational failures into Python exceptions. Panics must not cross the
  Python boundary.
- **Plug-in manifests**: Validate manifests and boundary values before use. Compatibility does not establish
  trust.
- **Native plug-ins**: Manifest validation is not a security control. Never load an untrusted native library.
- **Cross-language data**: Preserve native domain validation, state-transition rules, and resource limits
  during deserialization and callback dispatch.

See the [FFI memory contract](ffi.md) and [plug-in artifact contract](plugins.md) for the caller obligations
at those boundaries.

#### Configuration and diagnostics

- **Defaults**: Missing, malformed, or ignored configuration must choose the lower-authority behavior unless
  a documented compatibility contract requires another result.
- **Environment fallback**: Never mix credential namespaces, accounts, deployments, or networks.
- **Diagnostic context**: Keep enough context to identify the failed boundary without exposing secrets or
  repeating unbounded attacker-controlled content.
- **Swallowed failures**: Diagnose possible data loss, stale protection, or unknown execution state. Do not
  re-log a secret-bearing failure at a less protected layer.
- **Redaction coverage**: Apply the successful path's policy to debug, trace, serialization, and exceptions.

### Known limitations

The runtime has known limits that reviews and hardening work must preserve accurately:

- **Command delivery**: Live commands are not exactly once. Some adapters can retry commands that fail the
  shared safety test.
- **Persistence timing**: Cache and event-store writes can lag venue transport. A process can fail after the
  venue receives a command but before local state becomes durable.
- **Blockchain exception**: `BlockchainExecutionClient` uses a stricter
  [persist-before-broadcast](../integrations/blockchain.md#persist-before-broadcast) contract.
- **Resource bounds**: Some live channels and retained paths remain unbounded. Limits vary by component and
  transport.
- **Adapter backpressure**: Some live event channels are intentionally unbounded under the
  [adapter contract](adapters.md#backpressure).
- **Bounding changes**: Require a shared design, not an adapter-local limit.
- **Blockchain readiness**: `BlockchainExecutionClient` is not production-ready. Unsupported order operations
  fail closed.
- **Production defaults**: Some live-node and adapter configurations default to production. Omission does not
  mean testnet or sandbox.
- **Process isolation**: Strategies, Python applications, and native plug-ins share the trusted process and
  its operating-system permissions. The runtime does not sandbox them.
- **C FFI callers**: Memory safety depends on callers meeting the ownership and lifetime contract.
- **Duplicate fills**: Protection depends on retained trade identities. Without them and venue history,
  recovery cannot infer exactly-once quantity application.
- **External evidence**: A trusted store or venue can provide false or incomplete data. Reconciliation can
  use only available protocol evidence.
- **External publishers**: Type registration does not authenticate publishers, and Redis ingress supplies no
  provenance. Deployments must control stream writers.
- **HTTP diagnostics**: Shared-client redaction omits its own origin context. Lower-layer TLS errors and
  dependency logs can still include the hostname.
- **PostgreSQL CLI diagnostics**: The masked connection string hides the password but retains the username,
  host, port, and database path.

These limits are not blanket accepted risks. A change that increases exposure, removes a compensating
control, or makes a lower-trust input reach a known limit can still introduce a reportable vulnerability.

### Reportable findings and severity context

A security finding requires a realistic boundary violation. This can start with a lower-trust actor or input,
or with protected data reaching a lower-trust recipient during ordinary operation. A correctness defect
becomes security-relevant when it exceeds intended authority, affects capital or protected state, exposes
confidential data, corrupts memory, or causes material loss of availability.

| Finding class                  | Reportable effect                                                                               | Severity increases when                                                             |
| ------------------------------ | ----------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| Execution authorization        | Creates or changes a live command without the intended authority or risk decision.              | The path is remote, uses default configuration, or can affect real capital.         |
| Replay or duplicate execution  | Repeats a state-changing request without a protocol-level safety guarantee.                     | An attacker can induce retries or the duplicate is difficult to reconcile.          |
| Credential exposure            | Reveals a key, token, secret-bearing URL, or signed payload with remaining broadcast authority. | The material permits trading, withdrawal, signing, broadcast, or cross-account use. |
| Authentication or cryptography | Accepts a forged identity, invalid signature, replay, downgrade, or wrong domain.               | The failure grants transaction authority or exposes private account data.           |
| Memory safety                  | Lets untrusted input cause undefined behavior across Rust, FFI, PyO3, or a plug-in.             | The input is remotely reachable or can produce code execution.                      |
| Storage or path isolation      | Injects a query or reads, writes, replaces, or deletes outside the intended target.             | The target contains credentials, executable code, or live recovery state.           |
| State integrity                | Applies malformed, stale, or misbound data as authoritative trading state.                      | Recovery or risk controls consume the corrupted state without failing closed.       |
| Availability                   | Lets bounded attacker input exhaust resources or stop a live protection indefinitely.           | The path is unauthenticated, low-cost, persistent, or blocks safe recovery.         |

The following cases do not establish a vulnerability by themselves:

- **Trusted code**: A strategy or plug-in deliberately uses authority already granted to the process.
- **Operator configuration**: A trusted operator supplies an unsafe endpoint, credential, permission, or
  deployment setting.
- **Venue facts**: A venue reports false economic facts that XiTrading cannot verify independently.
- **Development paths**: A test, example, or tool fails without a path to production assets or users.
- **Correctness**: A defect has no lower-trust trigger and does not weaken a security control.

An unsafe default, accidental disclosure to a lower-trust recipient, misleading configuration contract,
cross-boundary data leak, or failure to contain malformed input can make any of these cases reportable.

### Hardening priorities

Review boundaries in this order unless evidence shows a more urgent reachable risk:

| Priority | Boundary                         | First checks                                                                                   |
| -------: | -------------------------------- | ---------------------------------------------------------------------------------------------- |
|        1 | Execution authority and recovery | Risk bypass, retry safety, command identity, unknown outcomes, and reconciliation authority.   |
|        2 | Credentials and signing          | Secret lifetime, redaction, canonical payloads, nonce and expiry rules, and redirect policy.   |
|        3 | Network and protocol input       | Peer authentication, parser failure, size limits, decompression, queues, and reconnect state.  |
|        4 | Databases and file operations    | Query construction, grants, path containment, schema validation, durability, and deletion.     |
|        5 | FFI, PyO3, plug-ins, and unsafe  | Ownership, lifetime, panic containment, ABI validation, and attacker-controlled preconditions. |
|        6 | Configuration and diagnostics    | Environment selection, credential fallback, unsafe defaults, log injection, and redaction.     |

Supply-chain controls remain important, but the existing
[security policy](https://github.com/nautechsystems/nautilus_trader/blob/develop/SECURITY.md) and
[release security](#release-security) already define their threat model and verification paths.

### Assurance requirements

A security fix must name the invariant it restores and add the smallest test that proves the reachable
failure no longer crosses that boundary. Use the test type that matches the risk:

- **Unit and property tests**: Validation, state transitions, path rules, redaction, and exact signing input.
- **Cryptographic vectors**: Deterministic hashes and signatures, plus verification of randomized signatures.
- **Boundary tests**: Malformed input and limit values for parsers, decoders, serializers, and FFI metadata.
- **Fuzzing**: Remote byte streams, complex decoders, signing payloads, and path normalization.
- **Integration tests**: Transport policy, redirect rejection, database permissions, transactions, persistence
  recovery, and process-boundary failures.
- **Conformance tests**: Invariants shared by every venue implementation.

Tests must assert the protected outcome, not only that the operation returns an error or avoids a panic. Do
not add production flags, branches, accessors, or weaker defaults only to make a security test possible.
