# syntax=docker/dockerfile:1
ARG PHP_VERSION=8.4

# The storefront, built once.
FROM node:22-alpine AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci
COPY assets ./assets
RUN npm run build

FROM php:${PHP_VERSION}-apache AS app
ENV APP_ENV=production
RUN docker-php-ext-install pdo_mysql opcache
COPY . /var/www/html
COPY --from=assets /app/public/build /var/www/html/public/build
HEALTHCHECK --interval=30s CMD curl -fs http://localhost/health || exit 1
EXPOSE 80
