# cortex9-env-drift

Encuentra **variables de entorno que el código lee y nadie declaró**, las que están **declaradas pero nadie usa** y las que **solo existen en CI**, por lo que fallan al correr en local. Lee Rust, Go, Python, JS/TS y shell, y las cruza con `.env.example`, `docker-compose` y los workflows de GitHub Actions.

```bash
cargo install --git https://github.com/federiconbaez/cortex9-env-drift
env-drift            # analiza el directorio actual; sale con código 2 si faltan variables
```

## Por qué no alcanza con `grep`

Con `grep -r getenv` aparecen nombres dentro de comentarios, docstrings, strings de ayuda y expresiones regulares, y además hace falta una expresión distinta por lenguaje. `env-drift` usa **lexers propios por lenguaje**, que saben qué parte del código es un comentario y cuál es un string:

| lenguaje | lecturas reconocidas | lo que **no** cuenta |
|---|---|---|
| Rust | `env::var("X")`, `var_os`, `env!`, `option_env!`; `.unwrap_or*`/`.ok()` marcan un valor por defecto | `//`, `/* /* anidados */ */`, `r#"…"#`, lifetimes `'a` |
| Go | `os.Getenv("X")`, `os.LookupEnv("X")` | comentarios, strings con backticks |
| Python | `os.getenv`, `os.environ[...]`, `environ.get/setdefault/pop`, `from os import getenv` | `#`, `"""docstrings"""`, prefijos `r/f/b`, `self.environ[...]`, asignaciones `os.environ["X"] = …` |
| JS/TS | `process.env.X`, `process.env["X"]`, `import.meta.env.X`, `const { A, B = "d" } = process.env`, interpolaciones `${…}` | comentarios, strings, literales de regex |
| shell | `$X`, `${X}`, `${X:-def}` en MAYÚSCULAS | `#`, `'comillas simples'`, heredocs `<<'EOF'`, variables asignadas en el mismo script, variables del sistema |

Las lecturas con clave no literal, como `os.getenv(name)`, se informan aparte como **dinámicas**, porque no se pueden verificar.

## Categorías

- **faltantes:** las lee el código y no están declaradas en ningún lado. Si todas las lecturas tienen un valor por defecto, se marca `(tiene default)`.
- **solo en CI:** están en `env:` de un workflow, pero ni en `.env.example` ni en compose, así que en local fallan.
- **muertas:** están en `.env.example`, `.env.sample`, `.env.template` o `.env.dist`, incluso comentadas (`# FOO=1`), y ningún código las lee.
- **dinámicas:** lecturas sin nombre literal.

Las variables que define la plataforma (`CARGO_*`, `GITHUB_*`, `RUNNER_*`, `npm_*`, `NODE_ENV`) y las del sistema (`HOME`, `PATH`, …) no se exigen. Para ignorar otras, usá `--ignore A,B`.

## Uso

```bash
env-drift [DIR] [--format text|json] [--fail-on missing,ci-only,dead|none] [--ignore A,B]
```

Códigos de salida: `0` si no hay problemas, `2` si aparece alguna categoría de `--fail-on` (por defecto `missing`) y `1` ante un error de uso.

```
12 variables usadas · 10 declaradas · 6 faltantes · 3 sólo en CI · 4 muertas · 2 dinámicas

faltan en .env.example / compose / CI:
  DATABASE_URL  ← api/src/main.rs:5
  DEPLOY_TARGET (tiene default)  ← scripts/deploy.sh:5
  ...
sólo declaradas en CI (en local fallan):
  GRPC_TIMEOUT_MS  ← payments/main.go:12
muertas (declaradas, nadie las lee):
  LEGACY_FTP_HOST  (.env.example:4)
```

## Arquitectura (hexagonal)

```
 main.rs ──► app::analyze ──► domain (puro)
                │              ├─ lexer:     Rust/Go/JS (C-like) y Python
                │              ├─ extract:   patrones por lenguaje + shell
                │              └─ reconcile: faltantes / sólo-CI / muertas / dinámicas
     puertos: Workspace · DeclarationSource · Renderer
 adaptadores: FsWorkspace (recorrido de disco, .env*, compose, workflows YAML) · Text · Json
```

`scripts/check-hexagonal.sh` corre en CI y falla si el dominio importa I/O.

## Verificación

- **16 tests**: lexers (cada forma de string y comentario), extractores por lenguaje, reconciliación, parsers de `.env` y YAML (compose en lista y en mapa; `env` de workflow, job y step), y un fixture de integración con prueba de la CLI.
- **Fixture políglota** (`tests/fixtures/polyglot`): **15 casos sembrados** (6 faltantes, 3 solo en CI, 4 muertas y 2 dinámicas), todos detectados, más **16 señuelos** en comentarios, docstrings, strings crudos, regex, comillas simples y heredocs, con **0 falsos positivos**.
- `make demo` corre sobre el fixture y comprueba el código de salida 2.

## Límites

- No se resuelven constantes: `const KEY = "X"; os.Getenv(KEY)` cuenta como lectura dinámica.
- Las expresiones dentro de f-strings de Python no se analizan.
- En shell solo se consideran los nombres en MAYÚSCULAS, para no confundirlos con variables locales.
- Por ahora no lee `.env` de Kubernetes ni de Helm.
