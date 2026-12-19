# Windows Sandbox Manager — облачная сборка

Проект для приватного репозитория GitHub. C# v2.18, Rust-интерфейс v2.15
с обновлённым C# backend v2.18. Содержит исходники, иконку, workflow.

В GitHub Actions запустите **Build Windows Sandbox Manager** или дождитесь
автоматического запуска после загрузки исходников. Сборка производится
на Windows Server 2022, файлы доступны в Artifacts:
- WindowsSandboxManager-CSharp-v2.18: один EXE.
- WindowsSandboxManager-Rust-v2.15-with-CSharp-v2.18: EXE Rust и папка backend.

Rust запускает оригинальный Windows Sandbox самостоятельно. Hyper-V и LAB
используют дополнительный EXE C#. Распакуйте весь Rust-архив.
PowerShell используется только в облаке для проверки PE и SHA256, на ПК
пользователя не требуется. Сборка не устанавливает Hyper-V, не запускает
виртуалки и не тестирует интерфейс. Сам workflow пока не запускался.
GitHub Actions может расходовать минуты и место хранения артефактов.
