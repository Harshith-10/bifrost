# Bifrost Project Plan

## Phase 1: Architecture & Project Initialization
**Goal**: Set up the development environment and project structure.

- [ ] **Monorepo Setup**: Initialize Rust workspace.
- [ ] **Component Creation**:
    - `bifrost-d` (Daemon/Server): The remote service.
    - `bifrost-c` (Client): The local proxy client.
- [ ] **Cleanup**: Remove individual git repositories to ensure a clean monorepo.

## Phase 2: Core Implementation - Server (`bifrost-d`)
**Goal**: Create the persistent server that listens for connections and bridges them to SSH.

- [ ] **Dependency Management**: Add `iroh`, `tokio`, `anyhow`.
- [ ] **Persistent Identity**:
    - Implement `load_or_create_key` to save/load `SecretKey` from disk.
    - Ensure Node ID remains constant across restarts.
- [ ] **Connection Handling**:
    - Initialize `iroh::node::Node`.
    - Print Ticket/Node ID on startup.
    - listen for ALPN `bifrost-ssh/1`.
- [ ] **Authentication**:
    - Implement handshake to read Access Token.
    - Verify token against configured secret.
- [ ] **Traffic Forwarding**:
    - Establish connection to `127.0.0.1:22`.
    - Set up bidirectional copy between generic `iroh` connection and TCP stream.

## Phase 3: Core Implementation - Client (`bifrost-c`)
**Goal**: Create the client capable of proxying standard IO to the Bifrost server.

- [ ] **CLI Implementation**: Accept `--node-id` and `--token` arguments.
- [ ] **Connection Logic**:
    - Connect to remote Node ID using `iroh`.
    - Authenticate using the provided token.
- [ ] **IO Piping**:
    - Pipe `stdin` -> `iroh` stream.
    - Pipe `iroh` stream -> `stdout`.

## Phase 4: System Integration & Persistence
**Goal**: Make the server robust and integrate with system startup.

- [ ] **Systemd Service**: Create `bifrost.service` for auto-start on boot.
- [ ] **Configuration**: Define arguments/env vars for key path and tokens.

## Phase 5: Client-Side UX
**Goal**: Integrate with SSH for seamless usage.

- [ ] **SSH Config**: document `ProxyCommand` usage.
- [ ] **Testing**: Verify `ssh <host>` functionality works end-to-end.
