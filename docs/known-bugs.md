# Реестр дефектов VintageVoice

## VV-001 - мерцание кнопок при вводе

Исправлено в рабочей ветке fix/stable-controls на базе 5c01a69, Windows x64 release с GUI. Проверка после слияния в feature/studio-82 остаётся открытой.

При каждом изменении текста кнопки прослушивания и записи тускнели, а график пропадал до завершения синтеза. Ожидается стабильное отображение с заменой волны при готовности новой записи. Подтверждено на 5c01a69 сравнением кадров и тестом egui. Причина - привязка доступности кнопок к временному отсутствию PCM.

Регрессия в src/gui.rs - typing_keeps_both_keys_stable, early_save_uses_latest_text_and_never_opens_after_a_new_edit и shortcut_skips_delay_even_after_empty_input. Локальные материалы и снимки в tasks/stable-controls/stable-controls.md и tasks/stable-controls/visual-qa/.
