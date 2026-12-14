# Pohjakartta omalla Planetiler-profiililla

Sovelluksen tyyli `namedFlavor('black')` käyttää Protomaps-skeemaa. Siksi profiili on Protomaps basemaps täsmälleen samassa versiossa 4.15.2 kuin sovelluksen nykyinen pohjakarttatiedosto.

Muutokset profiiliin ovat tiedostossa `basemaps-v4.15.2-sujuvuusvilkku.patch`.

- Kerros `roads` saa kentän `surface`, joka on OSM:n surface-arvo sellaisenaan zoomista 12 alkaen.
- Tieluokka on jo valmiiksi kentässä `kind_detail`, jossa on OSM:n highway-arvo.
- Vesi- ja maapolygonit voi antaa GeoPackagena valitsimella `--osm_water_path` tai `--osm_land_path`.

Rakennus tehdään komennolla `rakenna.sh`. Se tekee alueen 00430 otteen ja tiedoston `$KARTTADATA/planetiler/alue-00430.pmtiles`. Tiilet kattavat zoomit 11–15, jotka vastaavat alueella mittakaavoja 1:100 000 (zoom 11,4), 1:50 000 (zoom 12,4) ja 1:10 000 (zoom 14,8). Tulos on 474 kt ja 38 tiiltä.

## Ympäristömuuttujat

| Muuttuja | Merkitys | Oletus |
|---|---|---|
| `KARTTADATA` | datakansio | `./karttadata` |
| `BASEMAPS_SRC` | basemaps-kloonin paikka | `./basemaps` |
| `OSM_PBF` | Suomen OSM-ote | `$KARTTADATA/finland-latest.osm.pbf` |
| `JAVA_HOME` | Java 21 | java PATHista |

Datakansiossa pitää olla `rajat/pno_2026.json`, `tiilipohja/osmdata/water-polygons-suomi.gpkg` ja `tiilipohja/osmdata/land-polygons-suomi.gpkg`. Kansiossa `$KARTTADATA/planetiler/data/sources` pitää olla `natural_earth_vector.gpkg.zip`, `daylight-landcover.gpkg`, `qrank.csv.gz` ja `pgf-encoding.zip`.

Väliaikaiskansio on `$TMPDIR/planetiler-00430`. Sen kannattaa olla sisäisellä levyllä. Ensimmäinen ajo, jossa väliaikaiskansio oli exFAT-levyllä, kaatui virheeseen `MessageInsufficientBufferException`. Syy on oletus, koska samaan aikaan vesi- ja maapolygonien tiedostot vaihdettiin.
