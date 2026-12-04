# CONTRATO — cortex9-env-drift

## Dolor
El código lee `DATABASE_URL`, pero `.env.example` no la tiene: el próximo dev pierde una hora. O `.env.example`
arrastra variables que nadie lee desde hace meses. O una variable existe sólo en el workflow de CI y en local falla.
Los `grep` no sirven: encuentran nombres en comentarios y strings, y no entienden cada lenguaje.

## Dominio (puro)
- **Lexers por lenguaje** (Rust, Go, Python, JS/TS, shell) que producen tokens `Ident`, `Str(valor)`, `Punct`, descartando
  comentarios y respetando todas las formas de string (raw de Rust `r#"…"#`, backticks de Go/JS, triple comilla y prefijos de Python,
  comillas simples literales de shell). Un nombre dentro de un comentario o de un string ajeno **no** es un uso.
- **Extractores** sobre la secuencia de tokens:
  - Rust: `env::var("X")`, `env::var_os("X")`, `env!("X")`, `option_env!("X")`.
  - Go: `os.Getenv("X")`, `os.LookupEnv("X")`.
  - Python: `os.getenv("X")`, `os.environ["X"]`, `os.environ.get("X")`, `environ[...]`, `getenv(...)`.
  - JS/TS: `process.env.X`, `process.env["X"]`, `import.meta.env.X`.
  - shell: `$X`, `${X}`, `${X:-…}` con nombres en MAYÚSCULAS, excepto variables asignadas en el mismo script y variables del sistema.
  - Una búsqueda con argumento no literal se registra como **dinámica** (no se puede verificar).
- **Reconciliación** `reconcile(usos, declaraciones, ignorar) -> Report` con cuatro categorías:
  `missing` (usada, no declarada en ningún lado), `ci-only` (usada, declarada sólo en CI), `dead` (en archivo `.env*` de ejemplo, nunca usada)
  y `dynamic`.

## Puertos
- `Workspace`: lista archivos de código con su lenguaje y contenido.
- `DeclarationSource`: variables declaradas con su origen (`env-file`, `compose`, `ci`).
- `Renderer`.

## Adaptadores
- Recorrido de disco que omite `.git`, `target`, `node_modules`, `vendor`, `.venv`, `dist`, `build`.
- Declaraciones: `.env.example|.env.sample|.env.template|.env.dist`, `docker-compose*.yml|compose*.yml` (`environment` en lista o mapa), `.github/workflows/*.yml` (`env` en workflow, job y step).
- Render texto y JSON.

## CLI y salida
`env-drift [DIR] [--format text|json] [--fail-on missing,dead,ci-only] [--ignore A,B]`. Por defecto falla (código 2) con `missing`.

## Aceptación
- Fixture políglota con **15 casos sembrados** (missing, dead, ci-only, dinámicos) y **señuelos** en comentarios y strings de cada lenguaje:
  detección 15/15 y 0 falsos positivos.
- Tests de lexer por lenguaje para cada forma de string y comentario.
