# Tareas

## 1. Servidor

- [x] 1.1 Migración con `multiple` en las preguntas; verificar con el ensayo de datos que ninguna fila existente cambia
- [x] 1.2 Aceptar y devolver `multiple`, y tratar su cambio como pregunta nueva; verificar con pruebas, incluida una pregunta sin el campo
- [x] 1.3 Ajuste `project_order`, solo para la sesión de la persona; verificar que con credencial de agente se rechaza
- [x] 1.4 Orden de la cola por espera de 60 minutos, lista y llegada, y nuevo reparto al guardar la lista; verificar con una prueba por escenario

## 2. Web

- [x] 2.1 Casillas, texto propio y «Enviar respuesta» en las preguntas múltiples; verificar en Chrome a 360 y 1440 px, en claro y oscuro, y solo con teclado
- [x] 2.2 Lista de proyectos en Ajustes con botones para subir, bajar y quitar; verificar igual que 2.1

## 3. Programa y skill

- [x] 3.1 Avance cada 5 minutos y pedido de partir a los 30 en `coord run`; verificar con tiempos cortos en una prueba
- [ ] 3.2 Documentar `multiple` y quitar `turno.sh` en la skill y los README; verificar que un agente nuevo pregunta con varias opciones solo con la skill

## 4. Entrega

- [x] 4.1 Aceptación completa con las imágenes de producción
- [ ] 4.2 Publicar servidor, web y programa; verificar en producción una pregunta múltiple, el orden entre dos proyectos y que los datos siguen iguales
- [ ] 4.3 Retirar `turno.sh` de la PC con su cola vacía; verificar una prueba de otro proyecto con el `coord` nuevo

## Cierre del 2026-12-31

La persona pidió archivar. El código está publicado en la 0.4.0. Las casillas sin marcar no se comprobaron: 3.2, 4.2, 4.3.
