# Anotar gastos desde el iPhone

El atajo guarda cada gasto en una hoja de tu Google Drive. Kite lo trae al abrirse y tú lo confirmas. No tiene costo y el PC puede estar apagado.

## 1. Crear la hoja (una sola vez)

1. Abre [sheets.new](https://sheets.new) y ponle un nombre, por ejemplo «Bandeja Kite».
2. Entra a **Extensiones › Apps Script**.
3. Borra lo que haya en `Código.gs`, pega el contenido de [Codigo.gs](Codigo.gs) y guarda.
4. Arriba, elige la función `configurar` y pulsa **Ejecutar**. Acepta los permisos. Google avisa que la app no está verificada porque la acabas de crear tú: entra en **Configuración avanzada › Ir a…**.
5. En el **Registro de ejecución** aparecen dos claves. Cópialas:
   - `kite_…` va en Kite.
   - `cel_…` va en el iPhone.

## 2. Publicarla

1. **Implementar › Nueva implementación › Aplicación web**.
2. **Ejecutar como:** Yo. **Quién tiene acceso:** Cualquier persona. Sin una de las claves, el script no muestra ni guarda nada.
3. Copia la URL que termina en `/exec`.

Si más adelante cambias el código, usa **Administrar implementaciones › Editar › Nueva versión** para conservar la misma URL.

## 3. Conectar Kite

En **Ajustes › Celular**, pega la URL y la clave `kite_…`, y pulsa **Probar y guardar**.

## 4. Armar el atajo en el iPhone

Abre **Atajos**, toca **+** y agrega estas cuatro acciones. Los nombres pueden variar un poco según tu versión de iOS.

1. **Solicitar entrada**, tipo **Número**: «¿Cuánto?»
2. **Solicitar entrada**, tipo **Texto**: «¿En qué?»
3. **Obtener contenido de URL**: pega la URL `/exec`. Despliega las opciones, elige método **POST** y cuerpo **JSON**, y agrega estos campos:

   | Campo | Tipo | Valor |
   |---|---|---|
   | `clave` | Texto | tu clave `cel_…` |
   | `accion` | Texto | `agregar` |
   | `valor` | Número | la respuesta del paso 1 |
   | `detalle` | Texto | la respuesta del paso 2 |

4. **Mostrar notificación** con el resultado del paso 3. Si dice `"ok":true`, quedó guardado.

Ponle nombre, ícono y color, y elige **Agregar a pantalla de inicio**. También puedes abrirlo con dos toques en la parte de atrás del iPhone: **Ajustes › Accesibilidad › Tocar › Tocar atrás**.

## Si algo falla

- **No aparece la notificación:** el iPhone no tenía internet. El gasto no se guardó; repítelo.
- **«Clave incorrecta»:** revisa que en el iPhone esté la clave `cel_…` y en Kite la `kite_…`.
- **«La URL no respondió como la bandeja de Kite»:** revisa que el acceso sea «Cualquier persona» y que la URL termine en `/exec`.

## Seguridad

- No compartas el atajo: lleva tu clave. Con ella solo se pueden agregar gastos, no leerlos.
- La clave `kite_…` queda guardada en `Kite.db`. No compartas ese archivo ni subas las claves a GitHub.
- Para cambiar una clave, bórrala en **Configuración del proyecto › Propiedades del script**, ejecuta `configurar` otra vez y actualiza Kite o el atajo.
