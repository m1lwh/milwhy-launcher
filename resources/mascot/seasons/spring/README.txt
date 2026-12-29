MILWHARIO FOX — ПАКЕТ АНИМАЦИЙ МАСКОТА
Версия: 1.0.0

СОДЕРЖИМОЕ
- animations/ — 72 зацикленных GIF-клипа с прозрачным фоном, 256×256.
- poses/ — 16 отдельных PNG-поз маскота, также с прозрачным фоном.
- mascot/ — оригинальный портрет и отдельная прозрачная full-body поза.
- preview.html — офлайн-просмотр всех 72 анимаций (открой файл в браузере).
- js/milwhario-mascot.js — маленький JS-помощник для переключения анимаций.
- css/mascot.css — базовые CSS-классы размеров и отображения.
- manifest.json — список файлов и метаданные.

КАК ПОДКЛЮЧИТЬ В ЛАУНЧЕРЕ
1) Скопируй папки animations/, css/ и js/ в ресурсы своего лаунчера.
2) Добавь на страницу элемент:
<img id="launcher-mascot" class="milwhario-mascot" src="animations/idle.gif" alt="Mascot">
3) Подключи CSS и JS:
<link rel="stylesheet" href="css/mascot.css">
<script src="js/milwhario-mascot.js"></script>
4) Переключай клипы:
MilwharioMascot.setAnimation("#launcher-mascot", "walk");
Допустимые имена можно получить через MilwharioMascot.listAnimations().

ПРИМЕЧАНИЕ О КАЧЕСТВЕ ДВИЖЕНИЙ
Это готовый 2D/UI-пакет для лаунчера, а не ригованная 3D-модель.
Кадры поз созданы в одном визуальном стиле; ходьба, бег, прыжок, приземление, сидение и сон используют соответствующие нарисованные позы.
Остальные клипы комбинируют позы с покачиванием, поворотом, масштабированием и пиксельными эффектами.
Поэтому, например, tail-wag двигает всё изображение, а не отдельный хвост; wave — стилизованная анимация приветствия, а не отдельная анимация кисти.
Для настоящей независимой анимации рук, хвоста, ушей и ног понадобятся отдельные слои/спрайты с разметкой или 3D-риг.

КАТАЛОГ 72 АНИМАЦИЙ
01. idle — Обычное спокойное состояние маскота. [Базовые состояния] — animations/idle.gif
02. idle-breathe — Мягкое дыхание: лёгкое сжатие и подъём корпуса. [Базовые состояния] — animations/idle-breathe.gif
03. idle-bob — Небольшое покачивание вверх-вниз. [Базовые состояния] — animations/idle-bob.gif
04. idle-sway — Спокойное покачивание из стороны в сторону. [Базовые состояния] — animations/idle-sway.gif
05. idle-blink — Периодическое моргание. [Базовые состояния] — animations/idle-blink.gif
06. idle-look-around — Маскот оглядывается по сторонам. [Базовые состояния] — animations/idle-look-around.gif
07. walk — Обычная ходьба. [Передвижение] — animations/walk.gif
08. walk-left — Ходьба влево (зеркальный цикл). [Передвижение] — animations/walk-left.gif
09. walk-right — Ходьба вправо. [Передвижение] — animations/walk-right.gif
10. walk-slow — Медленная, размеренная ходьба. [Передвижение] — animations/walk-slow.gif
11. run — Бег. [Передвижение] — animations/run.gif
12. sprint — Быстрый спринт с более резким наклоном. [Передвижение] — animations/sprint.gif
13. jump — Обычный прыжок. [Прыжки и физика] — animations/jump.gif
14. jump-high — Высокий энергичный прыжок. [Прыжки и физика] — animations/jump-high.gif
15. hop — Короткий лёгкий подпрыгивающий жест. [Прыжки и физика] — animations/hop.gif
16. double-hop — Два последовательных прыжка. [Прыжки и физика] — animations/double-hop.gif
17. fall — Падение с небольшим вращением. [Прыжки и физика] — animations/fall.gif
18. land — Приземление с амортизацией. [Прыжки и физика] — animations/land.gif
19. sit — Спокойно сидит. [Отдых] — animations/sit.gif
20. sit-idle — Сидячая поза с лёгким покачиванием. [Отдых] — animations/sit-idle.gif
21. sleep — Засыпает и спокойно спит. [Отдых] — animations/sleep.gif
22. sleep-deep — Глубокий сон с размеренным движением. [Отдых] — animations/sleep-deep.gif
23. wake-up — Пробуждение после сна. [Отдых] — animations/wake-up.gif
24. yawn — Потягивание/сонное пробуждение. [Отдых] — animations/yawn.gif
25. happy — Радостная реакция. [Позитивные эмоции] — animations/happy.gif
26. excited — Очень радостное подпрыгивание. [Позитивные эмоции] — animations/excited.gif
27. blush — Смущённая реакция с сердечком. [Позитивные эмоции] — animations/blush.gif
28. love — Маскот показывает симпатию; появляются сердечки. [Позитивные эмоции] — animations/love.gif
29. laugh — Весёлое покачивание от смеха. [Позитивные эмоции] — animations/laugh.gif
30. shy — Смущённо прячется и слегка покачивается. [Позитивные эмоции] — animations/shy.gif
31. surprised — Удивлённая реакция. [Реакции] — animations/surprised.gif
32. confused — Недоумение с вопросительным знаком. [Реакции] — animations/confused.gif
33. angry — Сердитая реакция. [Реакции] — animations/angry.gif
34. sad — Грустное покачивание. [Реакции] — animations/sad.gif
35. dizzy — Головокружение после резкого движения. [Реакции] — animations/dizzy.gif
36. hurt — Короткая реакция на урон/неприятность. [Реакции] — animations/hurt.gif
37. wave — Приветствие лёгким покачиванием корпуса. [Жесты и общение] — animations/wave.gif
38. point — Указывает на что-то рядом (условный UI-жест). [Жесты и общение] — animations/point.gif
39. shrug — Пожимает плечами / не знает ответа. [Жесты и общение] — animations/shrug.gif
40. nod — Небольшой утвердительный кивок. [Жесты и общение] — animations/nod.gif
41. head-shake — Отрицательно качает головой. [Жесты и общение] — animations/head-shake.gif
42. thinking — Задумчивое состояние с вопросительным знаком. [Жесты и общение] — animations/thinking.gif
43. dance — Простой весёлый танец. [Танцы] — animations/dance.gif
44. dance-bounce — Танец с подпрыгиваниями. [Танцы] — animations/dance-bounce.gif
45. dance-sway — Танец с покачиванием. [Танцы] — animations/dance-sway.gif
46. spin — Короткое вращение персонажа. [Танцы] — animations/spin.gif
47. wiggle — Быстрое забавное покачивание. [Танцы] — animations/wiggle.gif
48. groove — Ритмичное движение под музыку. [Танцы] — animations/groove.gif
49. loading — Ожидание загрузки. [Состояния интерфейса] — animations/loading.gif
50. waiting — Спокойно ждёт действия пользователя. [Состояния интерфейса] — animations/waiting.gif
51. success — Показывает успешное завершение операции. [Состояния интерфейса] — animations/success.gif
52. error — Показывает ошибку. [Состояния интерфейса] — animations/error.gif
53. warning — Предупреждающая реакция. [Состояния интерфейса] — animations/warning.gif
54. attention — Привлекает внимание пользователя. [Состояния интерфейса] — animations/attention.gif
55. appear — Плавное появление из уменьшенного размера. [Переходы и эффекты] — animations/appear.gif
56. disappear — Плавное исчезновение с уменьшением. [Переходы и эффекты] — animations/disappear.gif
57. pop-in — Быстрое появление с пружинящим эффектом. [Переходы и эффекты] — animations/pop-in.gif
58. pop-out — Быстрое уменьшение и исчезновение. [Переходы и эффекты] — animations/pop-out.gif
59. hover — Плавное парение над нижней точкой. [Переходы и эффекты] — animations/hover.gif
60. pulse — Мягкая пульсация для выделения маскота. [Переходы и эффекты] — animations/pulse.gif
61. tail-wag — Покачивание маскота, имитирующее движение хвоста. [Лисьи движения] — animations/tail-wag.gif
62. ear-twitch — Короткие резкие подёргивания. [Лисьи движения] — animations/ear-twitch.gif
63. fox-bounce — Пружинистое лисье подпрыгивание. [Лисьи движения] — animations/fox-bounce.gif
64. fox-curl — Сворачивается в уютную позу. [Лисьи движения] — animations/fox-curl.gif
65. playful — Игривое движение с быстрым изменением позы. [Лисьи движения] — animations/playful.gif
66. pounce — Короткий рывок вперёд и возврат. [Лисьи движения] — animations/pounce.gif
67. victory — Победная радостная реакция. [Игровые события] — animations/victory.gif
68. defeat — Усталое/расстроенное состояние. [Игровые события] — animations/defeat.gif
69. typing — Ритмичная анимация ожидания ввода. [Игровые события] — animations/typing.gif
70. gaming — Сосредоточенное состояние во время игры. [Игровые события] — animations/gaming.gif
71. level-up — Анимация повышения уровня. [Игровые события] — animations/level-up.gif
72. achievement — Реакция на получение достижения. [Игровые события] — animations/achievement.gif

ТЕХНИЧЕСКИЕ ДАННЫЕ
- GIF, прозрачный фон, бесконечный loop.
- В каждом GIF от 5 до 10 уникальных кадров после удаления повторяющихся; скорость зависит от анимации.
- Базовый холст 256×256 px.
- Подходит для HTML/CSS/JS, Electron и WebView. Для JavaFX можно загрузить GIF как Image.