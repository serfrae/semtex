# Semtex - Solana dEx Market Telegram EXecutor 
NOTE: This was a toy project to basically wash trade pumpfun pools, is not suitable for personal use.

## Setup
First edit the `Config.toml` file to include your: 
1. Telegram Bot Token (`telegram_token`)
2. Ngrok URL (`webhook_url`) 
3. Solana RPC URL (`rpc_url`)
4. RPC API Key (`api_key`)
5. Withdrawal wallet public keys (`wallet_a` and `wallet_b`)

You may also want to edit the trade duration (`trade_duration`) and the trade percentage (`trade_percentage`).

Then run the install script to setup the program. (You must have Rust installed on your system).
```
./setup.sh
```

If the script doesnt run you may need to give it permission to execute.
```
chmod +x setup.sh
```

The install script will copy the `Config.toml` file to `~/.config/semtex/Config.toml` and compile the program.

## Running
Once the program has compiled and been installed you can run it with the following command:
```
semtex
```
You may then start to interact with the bot on Telegram.

On first run the bot will generate a keypair which is stored at 
```
~/.config/semtex/semtex.json
```

Telegram should inform you of the it's public key, you must fund this key with SOL in order to trade.
You may also retrieve the public key from your terminal if you have the solana cli installed using:
```
solana address -k ~/.config/semtex/semtex.json
```
You may retrieve it's secret key using:
```
echo ~/.config/semtex/semtex.json
```

Once the wallet is funded you may then start the trading bot by selecting `Start` from the Telegram bot menu.
Trading can be halted at any time by selecting `Stop` from the Telegram bot menu.

Other instructions are available in the Telegram bot menu.

To withdraw funds at this point the simplest way is to use the solana cli or copy the secret key into a wallet of your choice like Phantom or Backpack and transfer using their interfaces.
