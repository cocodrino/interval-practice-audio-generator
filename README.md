# Interval Practice Audio Generator

App de escritorio para generar audios de intervalos musicales para práctica.

Eliges los intervalos, el instrumento, el idioma de la voz y los tiempos, y la app genera un MP3: una voz dice el nombre de cada intervalo, suenan las dos notas y después un fragmento de una canción conocida donde aparece ese intervalo, con sus notas resaltadas.

## Uso

```sh
cargo run
```

Requiere macOS (usa las voces del sistema) y `lame` para crear el MP3.
