# Rust Poster App

## Setup
### Windows Local Run Requirements (No attestation yet)
* Git
* MySQL (install via the two methods:)
    * Docker Desktop 
    * MySQL Community Server
* Rust (from rustup installation)
    * Visual Studio Build Tools (install from rustup)

**MUST HAVE IN REPO**  
`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `src\`, `static\`

Sesame is pulled from GitHub rather than being downloaded 

### Setup Instructions

1. Install everything above
2. Clone `ds593-sesame-attest` repo
3. Start MySQL
4. cd into `rust-simplified` folder, and run `cargo run`
5. open the localhost at http://127.0.0.1:8000

## Endpoints
4 endpoints:
* POST /login
* POST /logout
* POST /comment
* POST /comments

### POST /login
`{"email": "alice@example.com"}`  
Checks the email contains an `@`, lower-cases it, and stores it in the `email` cookie (no password). Returns the email as a JSON string, e.g. `"alice@example.com"`. Setting the cookie is a Sesame sink, so its policy is checked before the cookie is written.

### POST /logout
No body needed.  
Removes the `email` cookie, so later requests have no logged-in user and Sesame refuses `/comment` and `/comments`. Returns `"logged out"`.

### POST /comment
`{"post_id": 1, "content": "Nice post!"}`  
Saves the comment with the logged-in email as the author, then returns every comment on that post as a list of `{"author", "content"}`. Before the INSERT, Sesame runs `AddCommentPolicy`, which only allows the write if the author is the logged-in user. The endpoint itself does not check for a login: if no one is logged in, Sesame refuses the write. The returned comments are checked by `ViewCommentPolicy`, like `/comments`.

### POST /comments
`{"post_id": 1}`  
Returns every comment on that post as a list of `{"author", "content"}`, without adding one. Comments read from the database carry `ViewCommentPolicy` on their `author` and `content` columns. As `load_comments` reads them, it asks Sesame to run that policy, which only allows the comments out to a logged-in user. A refusal comes back as a Sesame error and is returned as text, the same way `/comment` returns `AddCommentPolicy`'s refusal. A request with no `email` cookie gets `PolicyCheckFailed("Policy check failed ViewCommentPolicy")` instead of the comments.

## Code layout
* `src/main.rs`: the four endpoints, `load_comments` (reads comments and runs `ViewCommentPolicy` on them) and start-up (database tables, routes, the page)
* `src/policy.rs`: `ContextData` (who is logged in), `AddCommentPolicy` (only logged-in users write comments, under their own email) and `ViewCommentPolicy` (only logged-in users see comments): the rules Sesame enforces
* `static/index.html`: the test page served at `/`

Run `cargo run` from the `rust-simplified` folder: the page is served from the relative path `static`.

## Docker & Azure
All commands run from the `rust-simplified` folder. `<user>` is your Docker Hub username and `<RG>` is the resource group the instructor gave you.

### Build and run locally
```
docker build -t <user>/ds593-sesame-attest:v1 .
docker network create poster
docker run -d --name poster-mysql --network poster -e MYSQL_ROOT_PASSWORD=password -e MYSQL_DATABASE=poster mysql:8.0
docker run --rm --name poster-app --network poster -p 8000:8000 -e DATABASE_URL=mysql://root:password@poster-mysql:3306/poster <user>/ds593-sesame-attest:v1
```
Open http://127.0.0.1:8000. If the app exits with "can't reach MySQL", wait a few seconds for MySQL to start and run it again.

### Push
```
docker login
docker push <user>/ds593-sesame-attest:v1
```
`docker push` prints the image digest (`sha256:...`). Give that digest to the VM so it runs exactly this image.

### Deploy one DCsv3 VM
`azure/vm-template.json` creates one VM (default `Standard_DC1s_v3`, Ubuntu 22.04 Gen2), an NSG (port 22 from `sshSourceAddress`, port 8000 from anywhere), a public IP, a VNet and a NIC in `<RG>`. On first boot it installs Docker, then starts MySQL and the app as two containers.
```
az deployment group create -g <RG> --template-file azure/vm-template.json --parameters adminPublicKey="$(cat ~/.ssh/id_ed25519.pub)" image=docker.io/<user>/ds593-sesame-attest@sha256:<digest> mysqlRootPassword=<password> sshSourceAddress=<your-ip>/32
```
Or use the portal: "Deploy a custom template", then "Build your own template in the editor", and paste the file.
* The outputs give `appUrl` and `sshCommand`. First boot takes a few minutes; its log is `/var/log/cloud-init-output.log` on the VM.
* `mysqlRootPassword`: use only letters, digits, `-` and `_`.
* `installSgxTools` (default `true`) installs Intel SGX AESM/DCAP and `az-dcap-client`. The container doesn't need them to run. They're only needed for in-enclave attestation, which means running the app inside an SGX enclave (e.g. Gramine) so the hardware produces a quote that Microsoft Azure Attestation can verify. A plain `docker run` isn't measured by SGX. Pass `installSgxTools=false` to skip them.

### Cost
* Stop billing for compute when idle: `az vm deallocate -g <RG> -n ds593-sgx-vm` (start again with `az vm start`)
* When done: `az vm delete -g <RG> -n ds593-sgx-vm` also deletes the OS disk and the NIC. Then delete the rest: `az network public-ip delete -g <RG> -n ds593-sgx-vm-ip`, `az network vnet delete -g <RG> -n ds593-sgx-vm-vnet`, `az network nsg delete -g <RG> -n ds593-sgx-vm-nsg`
