// What runs at Railway: one app and one PostgreSQL 18, twice, as the environments "test-copy" and "live".
// docs/RUNBOOK.md says how the owner puts this in place: "railway config plan" shows every change first,
// "railway config apply" makes it. (railway.toml is no longer read by Railway since 1 January 2027.)
import { defineRailway, github, postgres, preserve, project, service } from 'railway/iac'

const singapore = 'asia-southeast1-eqsg3a'

export default defineRailway((ctx) => {
  const live = ctx.isEnvironment('live')

  const database = postgres('postgres', {
    region: singapore,
    // Not monthly: Railway keeps those for 89 days, and people are forgotten within 30.
    volume: { region: singapore, backupSchedules: ['DAILY', 'WEEKLY'] },
  })

  const app = service('app', {
    // CI moves the branch "test-copy" when every check is green. Only the owner moves "live".
    source: github('dibytes-software/pickleball-booking', { branch: live ? 'live' : 'test-copy' }),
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
      TEST_COPY: live ? 'false' : 'true',
      // Typed in once by the owner in each environment and sealed. .env.example explains each one.
      DATABASE_URL: preserve(),
      PUBLIC_URL: preserve(),
      SECRET_KEY: preserve(),
      RESEND_API_KEY: preserve(),
      RESEND_WEBHOOK_SECRET: preserve(),
      MAIL_FROM: preserve(),
      METRICS_TOKEN: preserve(),
      COPY_ENDPOINT: preserve(),
      COPY_BUCKET: preserve(),
      COPY_KEY_ID: preserve(),
      COPY_KEY_SECRET: preserve(),
      COPY_PUBLIC_KEY: preserve(),
      WATCH_HOURLY_COPY_URL: preserve(),
      WATCH_EMAILS_URL: preserve(),
      WATCH_NIGHTLY_CHECK_URL: preserve(),
      ...(live ? {} : { MAIL_ONLY_TO: preserve() }),
    },
  })

  return project('pickleball-booking', { resources: [database, app] })
})
