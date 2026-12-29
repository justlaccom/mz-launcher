# syntax=docker/dockerfile:1.7
# Site mz.laccom.net. Contexte de build : le dossier `src`.
FROM node:24-trixie-slim AS build
WORKDIR /app/site
COPY site/package.json site/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY shared/ /app/shared/
COPY site/ ./
RUN npm run build

FROM nginxinc/nginx-unprivileged:1-alpine
COPY site/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /app/site/dist /usr/share/nginx/html
EXPOSE 5917
HEALTHCHECK --interval=30s --timeout=3s CMD wget -qO /dev/null http://127.0.0.1:5917/ || exit 1
