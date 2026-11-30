# laserfoundry.app home page

Static page (HTML and CSS only, no JS). Cloudflare Pages publishes it together with the features page:

- Build command: `mkdir -p out && cp -r apps/laserfoundry-web/landing/. out/ && cp -r apps/laserfoundry-web/site/features out/features`
- Output directory: `out`

The browser app itself is published separately by `.github/workflows/pages.yml` at stitchfoundry.github.io/laserfoundry.

Preview: Cloudflare Pages builds this branch automatically once the project exists (laserfoundry-landing).
