# Foundry Worker

A Discord bot for integrating with the Foundry API

### Docker
- Install Docker for your system via your preferred method
- Install Docker compose if the `docker compose` command is not available (use `docker-compose` in place of `docker compose`)
- Start the docker engine

- Clone the repository

```bash
git clone https://github.com/MADMAN-Modding/Foundry-Worker
```
- Move to the docker folder
```bash
cd Foundry-Worker/docker/bot_data
```
- Copy the `bot_data/env.template` to `bot_data/.env`
- Turn on the REST API
- `docker compose up relay`
- Setup the Foundry REST API plugin following its documentation
- Create an API key with the default config and update the value in `.env`
- Create a Discord bot in the Developer Portal with the following permissions and scope: `bot`, `embed links`, `Send Messages`, `Send Messages in Threads`, & under the `Bot` page: Message Content Intent
- Create an API key and update the value in `.env`
- Start the bot
- `docker compose up bot`

  The bot and relay will start with Docker Engine.
  The URL field can be left default when using the Docker setup

## Developer documentation

- [Macros and helper functions](MACROS_AND_HELPERS.md)
