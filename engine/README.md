# VintageVoice Engine

Библиотека синтезирует речь локально. Вход - UTF-8 до 4096 символов, выход -
моно PCM 24 кГц, signed 16-bit. Для запуска не нужны GUI, аудиоустройство,
сеть или отдельное приложение VintageVoice.

## Подключение из Rust

Для соседних checkout добавьте зависимость в Cargo.toml приложения.

```toml
[dependencies]
vintagevoice-engine = { path = "../VintageVoice/engine" }
```

Cargo возьмёт версию из workspace VintageVoice. При передаче пакета отдельно
используйте распакованный архив, который подготовил `cargo package`. В нём
Cargo заменяет наследуемые поля на конкретные значения.

```rust
use vintagevoice_engine::{Voice, PRESETS, RATE, VERSION};

fn main() -> Result<(), String> {
    let index = PRESETS.iter().position(|v| v.0 == "Classic Toy")
        .ok_or("Нет пресета Classic Toy")?;
    let voice = Voice::preset(index).ok_or("Неизвестный голос")?;
    let speech = voice.synthesize_with_report("Звонит телефон.")?;
    if let Some(message) = speech.warning {
        eprintln!("{message}");
    }
    println!("{VERSION}, {RATE} Гц, {} отсчётов", speech.pcm.len());
    Ok(())
}
```

`Voice::default()` возвращает исходный голос на 140 Гц. Запись PRESETS
содержит имя, pitch, mouth и throat. Выбор по имени позволяет не зависеть от
позиции в списке. Доступны speed и sing. Диапазоны проверяет Voice::validate.
Метод synthesize возвращает только отсчёты. write_wav записывает их в пустой
файл. Для длинного текста делите вход на фразы, проверяйте ошибки каждого
блока и соединяйте PCM на одной частоте. Синтез одного вызова выполняется
синхронно и возвращает запись целиком.

## Словари и поставка

По умолчанию включена функция Cargo `stress`. Для облегчённого варианта
укажите `default-features = false` в зависимости. Ручная разметка ударения
и буква "ё" работают в обоих вариантах. Функция `serde` нужна только для
сериализации параметров. Пользовательские пресеты хранит приложение.

При распространении приложите [лицензию CMUdict](vendor/cmudict/LICENSE).
Если включён stress, приложите [атрибуцию](data/stress/NOTICE.txt) и
[лицензию данных ударений](data/stress/LICENSE). Таблицы встроены в библиотеку и не обновляются по сети.
Собственный код распространяется по [MIT](LICENSE).
