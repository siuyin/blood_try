const greetings = [
  "Hello, world.",
  "Bonjour le monde.",
  "Hola, mundo.",
  "Hallo, Welt.",
  "Ciao, mondo.",
]
let i = 0
document.getElementById("cycle").addEventListener("click", () => {
  i = (i + 1) % greetings.length
  document.querySelector("h1").textContent = greetings[i]
})
