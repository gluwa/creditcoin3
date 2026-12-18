# Use the base image from subquery-node service
FROM subquerynetwork/subql-node-substrate:v6.5.0@sha256:075d88582f47cea76649673434fd16ad1fe51ab269caddc92578e853ccb1b91e

# Switch to root user to install system dependencies
USER root

# Base image ships Node 26.13.0, vulnerable to CVE-2026-143945 (JSON.parse UAF); patched in 26.15.1.
# shortcut: drop this override once an upstream subql-node-substrate image ships Node >= 26.15.1.
COPY --from=node:26.15.1-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 /usr/local/bin/node /usr/local/bin/node

# Install Python and build tools using apk (Alpine Linux package manager)
RUN apk add --no-cache \
    python3 \
    py3-pip \
    build-base \
    gcc \
    g++ \
    make

# Switch to non-root user *before* setting the working directory
USER node

# Set the working directory inside the container
WORKDIR /app

# Copy the application files (as node user)
COPY --chown=node:node ./cc3-indexer .

# Build the project (as node user)
RUN yarn && yarn codegen && yarn build

# base image definition is at
# https://github.com/subquery/subql/blob/main/packages/node/Dockerfile
CMD ["-f", "/app", "--db-schema", "app", "--workers", "4", "--batch-size", "30", "--unfinalized-blocks", "true"]
