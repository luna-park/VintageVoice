# Реестр дефектов VintageVoice

## VV-001 - мерцание кнопок при вводе

Закрыто в 0.3.0. Исправление 9dff1c3 включено в main и тег v0.3.0 (635e021). Три теста регрессии прошли в конфигурации выпуска Windows x64 с GUI. Журнал в tasks/release-0.3.0/github-release/run1/full.log, строки 26, 33 и 34. Промежуточная ветка feature/studio-82 осталась на 5c01a69.

При каждом изменении текста кнопки прослушивания и записи тускнели, а график пропадал до завершения синтеза. Ожидается стабильное отображение с заменой волны при готовности новой записи. Подтверждено на 5c01a69 сравнением кадров и тестом egui. Причина - привязка доступности кнопок к временному отсутствию PCM.

Регрессия в src/gui.rs - typing_keeps_both_keys_stable, early_save_uses_latest_text_and_never_opens_after_a_new_edit и shortcut_skips_delay_even_after_empty_input. Локальные материалы и снимки в tasks/stable-controls/stable-controls.md и tasks/stable-controls/visual-qa/.
