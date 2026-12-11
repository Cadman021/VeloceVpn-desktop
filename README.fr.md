# Veloce VPN — Application de bureau et extension de navigateur

<p align="center">
  <img src="app-icon.png" alt="Veloce VPN" width="128" height="128" />
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.fa.md">فارسی</a> · <b>Français</b> · <a href="README.zh.md">中文</a> · <a href="README.ru.md">Русский</a>
</p>

Un client VPN Windows léger construit avec **Tauri** et **React** qui pilote [Xray-core](https://github.com/XTLS/Xray-core) directement depuis Rust — plus une extension Chrome/Edge qui réutilise la même interface.

Il télécharge une liste de serveurs vérifiés depuis le backend Veloce, vérifie chaque configuration Xray avec sa **signature Ed25519** avant utilisation, se connecte via un proxy SOCKS local sur `127.0.0.1` puis fait transiter le trafic par ce tunnel :

| Build | Comment le trafic est routé |
|---|---|
| **Bureau (Windows)** | À l'échelle du système : proxy des paramètres Internet de Windows (`HKCU\…\Internet Settings`), donc la plupart des applications — pas seulement le navigateur — passent par le tunnel |
| **Extension de navigateur** | `chrome.proxy` uniquement : seul le navigateur passe par le tunnel, les autres applications ne sont pas affectées |

Les deux partagent la même interface React, les mêmes fichiers de configuration statiques signés et le même format de configuration Xray.

> **Statut :** Windows uniquement, v1.1.0. macOS et Linux sont préparés mais la couche proxy n'est pas encore implémentée (le client y renvoie une erreur claire « non pris en charge »).

---

## Contenu

- [Fonctionnalités](#fonctionnalités)
- [Captures d'écran](#captures-décran)
- [Architecture](#architecture)
- [Installation](#installation)
- [Premier lancement](#premier-lancement)
- [Confidentialité et sécurité](#confidentialité-et-sécurité)
- [Compiler depuis les sources](#compiler-depuis-les-sources)
- [Systèmes pris en charge](#systèmes-pris-en-charge)
- [Processus de publication](#processus-de-publication)
- [Projets associés](#projets-associés)
- [Licence](#licence)

---

## Fonctionnalités

- Connexion/déconnexion en un clic avec un sélecteur d'emplacement regroupé par pays et par ville
- Test de latence pour un serveur unique ou pour toute la liste, plus un raccourci « serveur optimal »
- Indicateurs de débit et de ping en direct (le débit est mesuré à travers le tunnel lui-même)
- Liste d'exclusion : domaines qui doivent contourner le proxy (le bureau l'applique au proxy système, l'extension à `chrome.proxy`)
- Variante de configuration anti-pub (`*.adblock.json` sur le backend), avec rétrogradation automatique quand un serveur n'a pas de variante anti-pub
- Zone de notification avec indicateur de connexion ; fermer la fenêtre la masque dans la zone de notification pour qu'un clic accidentel ne coupe pas votre tunnel
- Démarrage automatique optionnel à la connexion Windows
- Thème sombre/clair et interface en anglais, persan, français, chinois et russe, avec une vraie mise en page RTL pour le persan
- **Pas de Python, pas d'API HTTP locale, pas de port 8000** : le client récupère directement les fichiers de configuration statiques et exécute Xray lui-même
- **Vérification de signature Ed25519** : chaque configuration téléchargée est vérifiée sur les octets bruts (sha256 + clé épinglée) avant l'analyse ; les configurations non signées ou altérées sont rejetées
- Cache hors ligne : la dernière liste de serveurs vérifiée se charge encore sans Internet, clairement marquée comme obsolète
- Garde d'instance unique et arrêt propre : quitter tue Xray, sans jamais laisser un proxy orphelin ou un port mort derrière

---

## Captures d'écran

<p align="center">
  <img src="docs/screenshots/home-dark.png" width="240" alt="Accueil (sombre)" />
  <img src="docs/screenshots/settings-dark.png" width="240" alt="Paramètres (sombre)" />
  <img src="docs/screenshots/bypass-dark.png" width="240" alt="Liste d'exclusion (sombre)" />
  <img src="docs/screenshots/home-light.png" width="240" alt="Accueil (clair)" />
  <img src="docs/screenshots/settings-light.png" width="240" alt="Paramètres (clair)" />
</p>

---

## Architecture

```
┌──────────────────────── Veloce VPN (Tauri shell, Rust) ───────────────────────┐
│  React UI (same code as the extension)                                       │
│      │ invoke()                                                              │
│      ▼                                                                       │
│  Rust commands                                                               │
│  · static fetch (multi-origin, timeouts, byte caps)                          │
│  · Ed25519 signature verify (raw bytes, pinned key)                          │
│  · config hardening (allowlist rebuild, own SOCKS port)                      │
│  · xray lifecycle (spawn, wait, tree-kill, temp cleanup)                     │
│  · system proxy (registry) / tray / autostart / native host registration     │
│      │ spawn                                                                 │
│      ▼                                                                       │
│  xray.exe (bundled resource, SOCKS on the port Rust picked)                  │
└───────────────────────────────────────────────────────────────────────────────┘
```

L'extension fait les mêmes tâches via un **hôte de messagerie native**
(`veloce-native-host.exe`, enregistré sous `com.veloce.vpn`), construit à partir
du même cœur Rust. Il n'y a aucun HTTP en boucle locale entre les parties de
l'application : le bureau utilise les commandes Tauri, l'extension la messagerie
native.

### Arborescence du dépôt

```
src/                    shared React UI (components, screens, i18n, platform shims)
src/background.js       extension service worker (chrome.proxy + native messaging)
src-tauri/src/lib.rs    shared Rust core: net, signing, xray_config, xray, locations, speed
src-tauri/src/main.rs   desktop app: Tauri commands, registry proxy, tray, autostart
src-tauri/src/bin/veloce-native-host.rs   extension native host (same core)
src-tauri/tauri.conf.json
scripts/                build helpers (extension, frontend, xray runtime, native host)
manifest.config.js      MV3 manifest; the public key is injected at build time
.github/workflows/      CI (build, tests, secret guard) and tagged release pipeline
```

### Emplacements à l'exécution

| Chemin | Rôle |
|---|---|
| `%APPDATA%\com.veloce.vpn\veloce-native-host-manifest.json` | manifeste de messagerie native écrit par l'application |
| `%APPDATA%\com.veloce.vpn\candidates-cache.json` | dernière liste de serveurs vérifiée, pour le repli hors ligne |
| `%APPDATA%\com.veloce.vpn\xray-current.json` | configuration durcie du tunnel en cours ; supprimée à l'arrêt |

---

## Installation

1. Ouvrez la page des [Releases](https://github.com/Cadman021/VeloceVpn-desktop).
2. Téléchargez `veloce-vpn_<version>_x64_en-US.msi` (ou l'installeur NSIS `veloce-vpn_<version>_x64-setup.exe`) pour la dernière version.
3. Comparez le SHA-256 avec `SHA256SUMS.txt` de la même version.
4. Lancez l'installeur et démarrez **Veloce VPN**. L'application n'a pas de certificat de signature de code, donc Windows SmartScreen peut avertir — « Plus d'infos → Exécuter quand même ».

**Prérequis :** Windows 10/11 x64 avec WebView2 (préinstallé sur les versions actuelles). Aucun droit administrateur n'est nécessaire : le proxy est une valeur de registre par utilisateur.

### Extension de navigateur

1. Téléchargez `veloce-extension.zip` depuis la même version et dézippez-le.
2. Ouvrez `chrome://extensions`, activez le **mode développeur**, choisissez **Charger l'extension non empaquetée** et sélectionnez le dossier dézippé.
3. Lancez l'application de bureau une fois : au démarrage, elle enregistre l'hôte de messagerie native pour l'ID d'extension compilé en elle. Cet ID figure dans les notes de version et est imprimé pendant le build.

L'extension a besoin de l'application de bureau installée — elle ne fournit pas son propre runtime Xray.

---

## Premier lancement

1. Le bouton d'alimentation se connecte au dernier emplacement utilisé, ou utilisez la carte d'emplacement / l'icône éclair pour choisir et tester des serveurs.
2. Une fois connecté, l'icône de la zone de notification passe à l'état « connecté » et la fenêtre affiche le débit en direct.
3. **Paramètres → Langue / Thème** change la langue et la palette de l'interface.
4. La **liste d'exclusion** ajoute des domaines qui ne doivent jamais passer par le tunnel (par ex. les sites bancaires).
5. Fermer la fenêtre garde l'application dans la zone de notification ; **Quitter** depuis le menu de la zone de notification déconnecte et quitte proprement.

---

## Confidentialité et sécurité

- Aucun SDK d'analyse, de publicité ou de rapport de plantage n'est inclus.
- Le client récupère la liste de serveurs et les configurations Xray depuis le backend Veloce en HTTPS. Ce serveur voit votre adresse IP et les métadonnées de requête standard. Les origines sont listées dans `src-tauri/src/net.rs`.
- **Chaque configuration Xray est signée** (Ed25519, `.sig` détaché). Le client vérifie la signature sur les octets téléchargés exacts avant l'analyse, sélectionne la clé publique épinglée par `key_id`, et rejette toute configuration qui échoue — un miroir compromis ne peut pas vous imposer une autre configuration. Comme Android, seuls les fichiers de configuration sont signés dans cette version ; la signature du manifeste arrive avec le contrat v2.
- Les configurations téléchargées sont traitées comme une entrée non fiable : le client reconstruit la configuration depuis une liste blanche (entrée loopback locale uniquement, un outbound proxy de protocole connu, règles de blocage validées) et ne fait jamais confiance au port contenu dans la configuration.
- Le trafic VPN est transporté par des serveurs tiers. Veloce n'exploite pas tous les serveurs de la liste et ne peut pas garantir la politique de journalisation d'un opérateur.
- Les configurations de serveur contiennent des identifiants de connexion ; elles sont écrites dans un fichier temporaire du profil utilisateur et supprimées quand le tunnel s'arrête.
- La déconnexion efface toujours le proxy système. Si l'application plante pendant une connexion, le prochain lancement détecte le proxy orphelin pointant vers un port mort et l'efface automatiquement.
- Un CSP strict est appliqué dans la fenêtre de bureau (`csp` dans `tauri.conf.json`).
- Aucune clé de signature ni aucun jeton n'est commité dans ce dépôt, et la CI échoue s'ils apparaissent. Voir [SECURITY.md](SECURITY.md).

---

## Compiler depuis les sources

### Prérequis

- Node.js 20+ et npm
- [Rust](https://www.rust-lang.org/tools/install) (stable, chaîne MSVC sous Windows)
- Prérequis Windows de Tauri v1 (Visual Studio Build Tools avec la charge de travail C++, runtime WebView2)

### 1. Extension

```bash
npm install
npm run build:ext          # → dist-extension/
npm run check:extension-id # prints the ID derived from the signing key
```

`build:ext` dérive l'ID d'extension depuis la clé de signature, l'épingle dans
`dist-extension/manifest.json` (`key`) et l'enregistre dans
`dist-extension/.extension-id`. Au premier lancement, une clé fraîche est
générée et ignorée par git. Pour réutiliser une clé précise (par exemple celle
que vos utilisateurs ont déjà installée), déposez-la sous
`veloce-extension-key.pem` à la racine du dépôt.

### 2. Runtime Xray

L'application de bureau et l'hôte natif exécutent `xray.exe` comme ressource
intégrée. Il n'est pas commité ; placez-le vous-même dans
`src-tauri/binaries/` (téléchargez-le depuis les
[releases de Xray-core](https://github.com/XTLS/Xray-core)) :

```bash
cp xray.exe <repo>/src-tauri/binaries/
# geoip.dat and geosite.dat are committed; replace them if you want newer maps
```

L'hôte de messagerie native est construit depuis les sources de ce dépôt :

```bash
npm run native-host        # → src-tauri/binaries/veloce-native-host.exe
```

### 3. Exécuter en développement

```bash
npm run dev:desktop     # Tauri window with hot reload (Vite on 127.0.0.1:1420)
npm run dev:ext         # extension dev server (Vite on 127.0.0.1:5173)
```

### 4. Compiler les installeurs

```bash
npm run build:desktop   # build:ext → frontend → native host → `tauri build`
                        # → MSI and NSIS in src-tauri/target/release/bundle/
```

`npm run build:desktop` lit `dist-extension/.extension-id` et le transmet au
build du frontend via `VITE_EXTENSION_ID`, pour que l'enregistrement de la
messagerie native corresponde toujours à l'extension livrée. Si `build:ext` n'a
pas tourné, l'application se compile quand même mais l'enregistrement de la
messagerie native est ignoré avec un avertissement.

Rien sous `src-tauri/binaries/` n'est commité, à l'exception des fichiers de
géodonnées Xray : Xray lui-même est fourni par l'étape ci-dessus et l'hôte natif
est construit depuis les sources de ce dépôt.

---

## Systèmes pris en charge

| | Windows | macOS | Linux |
|---|---|---|---|
| Application de bureau | ✅ proxy système via le registre | 🚧 nécessite `networksetup` | 🚧 nécessite `gsettings`/`nmcli` |
| Extension | ✅ Chrome / Edge | ✅ Chrome / Edge | ✅ Chrome / Edge |

La couche proxy vit dans le module `win_proxy` dans `src-tauri/src/main.rs` ;
ajouter une plateforme signifie implémenter `enable`/`disable`/`is_active`
pour elle et supprimer les stubs `not(target_os = "windows")`.

---

## Processus de publication

1. Incrémentez `version` dans `package.json`, `src-tauri/tauri.conf.json` et `src-tauri/Cargo.toml`, puis mettez à jour [CHANGELOG.md](CHANGELOG.md).
2. Commitez, puis étiquetez : `git tag -a v1.0.0 -m "v1.0.0"`.
3. Poussez l'étiquette : `git push origin v1.0.0`.

[`.github/workflows/release.yml`](.github/workflows/release.yml) construit alors et
attache à la release GitHub :

| Actif | Contenu |
|---|---|
| `veloce-vpn_<version>_x64_en-US.msi` | Installeur MSI Windows (WiX) |
| `veloce-vpn_<version>_x64-setup.exe` | Installeur NSIS Windows |
| `veloce-extension.zip` | Extension MV3 dépaquetée |
| `SHA256SUMS.txt` | Empreintes de chaque actif ci-dessus |

Le travail Linux construit encore les artefacts `.deb` et AppImage, mais ils ne sont
**pas** attachés à la release : la couche proxy est Windows uniquement, donc ces
paquets s'installeraient et se lanceraient sans jamais créer de tunnel. Le travail
est en `continue-on-error` et ne bloque pas une release.

Le travail Windows a besoin du runtime Xray (voir
[Compiler depuis les sources](#compiler-depuis-les-sources)). Il le récupère dans une étape `prepare`
(`scripts/prepare-sidecar.mjs`) depuis une archive zip :

1. Zippez **`xray.exe`** (optionnellement avec des `geoip.dat`/`geosite.dat` frais) et
   téléversez-le comme actif de release sur un tag `xray-v<version>`. Cela garde une
   URL HTTPS publique stable et aucun secret supplémentaire :

   ```powershell
   Compress-Archive -Path xray.exe -DestinationPath veloce-xray-1.1.0.zip -Force
   gh release create xray-v1.1.0 veloce-xray-1.1.0.zip \
     --title "Xray runtime v1.1.0" --notes "Xray binary for the desktop installer."
   ```

2. Ajoutez une **variable** de dépôt `VELOCE_XRAY_ARTIFACT` avec cette URL :

   ```bash
   gh variable set VELOCE_XRAY_ARTIFACT -R Cadman021/VeloceVpn-desktop \
     -b https://github.com/Cadman021/VeloceVpn-desktop/releases/download/xray-v1.1.0/veloce-xray-1.1.0.zip
   ```

Un bucket ordinaire ou un hébergeur statique fonctionne tout aussi bien — tout ce qui
sert le zip en HTTPS. Pour un actif *privé*, mettez un jeton dans `VELOCE_SIDECAR_TOKEN`
(`GITHUB_TOKEN` est le repli). L'ancien nom de variable `VELOCE_SIDECAR_ARTIFACT`
est toujours honoré. Si `VELOCE_XRAY_ARTIFACT` n'est pas défini, le travail journalise un
avertissement et publie un installeur shell uniquement, donc un artefact manquant n'est
jamais silencieux.

Localement, le même script fonctionne contre un dossier :

```powershell
$env:VELOCE_XRAY_DIR="C:\path\to\binaries"
node scripts/prepare-sidecar.mjs
```

### ID d'extension entre les releases

`VELOCE_EXTENSION_KEY` (**secret** du dépôt) contient la clé privée PEM qui
fixe l'ID d'extension. Défini, chaque release livre le même ID et les utilisateurs
gardent leur extension installée. Sans lui, chaque exécution génère une clé
jetable, l'ID change, et le résumé imprime un avertissement.

Pour générer et installer une clé fraîche :

```bash
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out veloce-extension-key.pem
npm run check:extension-id                          # e.g. ebgi…pnb
gh secret set VELOCE_EXTENSION_KEY -R Cadman021/VeloceVpn-desktop < veloce-extension-key.pem
```

L'ID imprimé par cette commande est celui à publier dans les notes de version.

---

## Projets associés

- [Veloce VPN pour Android](https://github.com/Cadman021/VeloceVpn-android) — client Flutter avec mode TUN et routage sélectif
- Backend Veloce — un pipeline planifié qui récupère, vérifie et publie des configurations Xray signées sous forme de fichiers statiques sur GitHub Pages / Cloudflare Pages

---

## Licence

Publié sous la **GNU Affero General Public License v3.0**
([LICENSE](LICENSE)) — la même licence que le client Android.

Veloce intègre ou lance les composants tiers suivants :

| Composant | Licence |
|---|---|
| [Xray-core](https://github.com/XTLS/Xray-core) | MPL-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Apache-2.0 / MIT |
| [React](https://github.com/facebook/react) | MIT |

Les binaires Xray ne sont **pas** distribués dans ce dépôt ; fournissez-les
vous-même en suivant les étapes ci-dessus.

---

<p align="center">
  Construit par <a href="https://github.com/Cadman021">Cadman</a>
</p>
