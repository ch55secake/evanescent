FROM docker.io/library/nginx@sha256:a8b39bd9cf0f83869a2162827a0caf6137ddf759d50a171451b335cecc87d236
COPY index.html /usr/share/nginx/html/index.html
ARG REVISION=local
RUN sed -i "s/BUILD_REVISION/$REVISION/" /usr/share/nginx/html/index.html
