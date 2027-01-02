// What runs at Railway: one app and one PostgreSQL 18, twice, as the environments "test-copy" and "live".
// docs/RUNBOOK.md says how the owner puts this in place: "railway config plan" shows every change first,
// "railway config apply" makes it. (railway.toml is no longer read by Railway since 1 January 2027.)
import { bucket, defineRailway, github, postgres, preserve, project, service } from 'railway/iac'

const singapore = 'asia-southeast1-eqsg3a'

export default defineRailway((ctx) => {
  const live = ctx.isEnvironment('live')

  // The backup schedule and PITR are not part of this file: docs/RUNBOOK.md, part F, step 4.
  const database = postgres('postgres', { region: singapore })
  // PITR makes this bucket by itself. An environment that has it must be in this list, or the next
  // "apply" deletes the bucket and with it the way back to any minute.
  const history = ['test-copy'].some((name) => ctx.isEnvironment(name))
    ? [bucket('Postgres-PITR', { region: 'sin' })]
    : []

  const app = service('app', {
    // CI moves the branch "test-copy" when every check is green. Only the owner moves "live".
    source: github('Jss-on/pickleball-booking', { branch: live ? 'live' : 'test-copy' }),
    build: { builder: 'DOCKERFILE', dockerfilePath: 'Dockerfile' },
    preDeploy: 'pickleball-booking migrate',
    // The running app never sees the login that owns the tables. Only "migrate" does.
    start: 'env --unset=DATABASE_OWNER_URL pickleball-booking serve',
    healthcheck: '/healthz',
    healthcheckTimeout: 120,
    replicas: { [singapore]: 1 },
    // After SIGTERM the app has 30 seconds to finish the requests and emails it is working on.
    deploy: { drainingSeconds: 30, restartPolicyType: 'ALWAYS' },
    env: {
      DATABASE_OWNER_URL: database.env.DATABASE_URL,
      // Typed in once by the owner in each environment and sealed. .env.example explains each one.
      DATABASE_URL: preserve(),
      PUBLIC_URL: preserve(),
      SECRET_KEY: preserve(),
      RESEND_API_KEY: preserve(),
      RESEND_WEBHOOK_SECRET: preserve(),
      MAIL_FROM: preserve(),
      METRICS_TOKEN: preserve(),
      SETUP_CODE: preserve(),
      COPY_ENDPOINT: preserve(),
      COPY_BUCKET: preserve(),
      COPY_KEY_ID: preserve(),
      COPY_KEY_SECRET: preserve(),
      DOWNLOAD_BUCKET: preserve(),
      DOWNLOAD_KEY_ID: preserve(),
      DOWNLOAD_KEY_SECRET: preserve(),
      COPY_PUBLIC_KEY: preserve(),
      WATCH_HOURLY_COPY_URL: preserve(),
      WATCH_EMAILS_URL: preserve(),
      WATCH_NIGHTLY_CHECK_URL: preserve(),
    },
  })

  return project('pickleball-booking', { resources: [database, app, ...history] })
})
