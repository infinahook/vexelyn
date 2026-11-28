# VEXELYN v0.39.1 — Multimodalité

## Livré

- images PNG, JPEG, WebP ;
- 3 images maximum par message ;
- 4 Mo maximum par image ;
- sélection et glisser-déposer ;
- aperçu miniature avant envoi ;
- validation MIME + signature réelle (magic bytes) ;
- payload OpenAI-compatible `image_url` en data URL ;
- payload Anthropic `image` base64 ;
- routage `needs_vision` ;
- refus backend si le modèle sélectionné déclare `vision: false`.

## Non livré

- persistance durable des images ;
- test réel avec un provider multimodal : la clé DeepSeek configurée renvoie
  HTTP 401, donc aucun appel réel n'est revendiqué ;
- OCR, audio, vidéo.

## Comportement d'erreur

Si une image est jointe et que le modèle sélectionné n'a pas la capacité vision,
l'API répond HTTP 400 avec une demande de choisir un modèle compatible. L'image
n'est pas silencieusement supprimée.
