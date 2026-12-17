# exiftool 参考表（T4）

由 `make-exif-matrix.py` 对 `174` 张矩阵图实测生成，exiftool 取自 `dist-electron/exiftool/`（12.79）。
「原始值」是 `-j -a -G1 -n` 的输出，「打印串」是 `-j -a -G1` 的输出，「遗留看到的」是默认文本输出按遗留规则解析后的值，「遗留最终输出」是遗留应用对这张图给出的结果（目标字段是 14 个字段之一，辅助标签是管线看到的输入元数据）。
带 `*` 的行是写入标签时 exiftool 报了警的图，见 `matrix/manifest.json` 的 `write_log`。

## Make

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `IFD0:Make=NIKON CORPORATION` | `IFD0:Make=NIKON CORPORATION` | `NIKON CORPORATION` | `NIKON CORPORATION` | make-nikon.jpg、make-nikon-d850.jpg、meter-nikon-0.jpg、meter-nikon-1.jpg 等 143 张 |
| `IFD0:Make=SONY` | `IFD0:Make=SONY` | `SONY` | `SONY` | make-sony.jpg、make-sony-a9m3.jpg、meter-sony-0.jpg、meter-sony-1.jpg 等 10 张 |
| `IFD0:Make=Canon` | `IFD0:Make=Canon` | `Canon` | `Canon` | make-canon.jpg、meter-canon-0.jpg、meter-canon-1.jpg、meter-canon-2.jpg 等 9 张 |
| `IFD0:Make=FUJIFILM` | `IFD0:Make=FUJIFILM` | `FUJIFILM` | `FUJIFILM` | make-fuji.jpg、meter-fuji-0.jpg、meter-fuji-1.jpg、meter-fuji-2.jpg 等 9 张 |
| `IFD0:Make=DJI` | `IFD0:Make=DJI` | `DJI` | `DJI` | make-dji.jpg |
| `IFD0:Make=Apple` | `IFD0:Make=Apple` | `Apple` | `Apple` | make-apple.jpg |

## Model

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `IFD0:Model=NIKON Z 6_2` | `IFD0:Model=NIKON Z 6_2` | `NIKON Z 6_2` | `NIKON Z 6_2` | make-nikon.jpg、meter-nikon-0.jpg、meter-nikon-1.jpg、meter-nikon-2.jpg 等 142 张 |
| `IFD0:Model=ILCE-7M4` | `IFD0:Model=ILCE-7M4` | `ILCE-7M4` | `ILCE-7M4` | make-sony.jpg、meter-sony-0.jpg、meter-sony-1.jpg、meter-sony-2.jpg 等 9 张 |
| `IFD0:Model=Canon EOS R5` | `IFD0:Model=Canon EOS R5` | `Canon EOS R5` | `Canon EOS R5` | make-canon.jpg、meter-canon-0.jpg、meter-canon-1.jpg、meter-canon-2.jpg 等 9 张 |
| `IFD0:Model=X-T5` | `IFD0:Model=X-T5` | `X-T5` | `X-T5` | make-fuji.jpg、meter-fuji-0.jpg、meter-fuji-1.jpg、meter-fuji-2.jpg 等 9 张 |
| `IFD0:Model=NIKON D850` | `IFD0:Model=NIKON D850` | `NIKON D850` | `NIKON D850` | make-nikon-d850.jpg |
| `IFD0:Model=ILCE-9M3` | `IFD0:Model=ILCE-9M3` | `ILCE-9M3` | `ILCE-9M3` | make-sony-a9m3.jpg |
| `IFD0:Model=FC3582` | `IFD0:Model=FC3582` | `FC3582` | `FC3582` | make-dji.jpg |
| `IFD0:Model=iPhone 15 Pro` | `IFD0:Model=iPhone 15 Pro` | `iPhone 15 Pro` | `iPhone 15 Pro` | make-apple.jpg |

## LensMake

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:LensMake=NIKON` | `ExifIFD:LensMake=NIKON` | `NIKON` | `NIKON` | make-nikon.jpg、make-nikon-d850.jpg、make-dji.jpg、make-apple.jpg 等 143 张 |
| `ExifIFD:LensMake=SONY` | `ExifIFD:LensMake=SONY` | `SONY` | `SONY` | make-sony.jpg、make-sony-a9m3.jpg、meter-sony-0.jpg、meter-sony-1.jpg 等 10 张 |
| `ExifIFD:LensMake=Canon` | `ExifIFD:LensMake=Canon` | `Canon` | `Canon` | make-canon.jpg、meter-canon-0.jpg、meter-canon-1.jpg、meter-canon-2.jpg 等 9 张 |
| `ExifIFD:LensMake=FUJIFILM` | `ExifIFD:LensMake=FUJIFILM` | `FUJIFILM` | `FUJIFILM` | make-fuji.jpg、meter-fuji-0.jpg、meter-fuji-1.jpg、meter-fuji-2.jpg 等 9 张 |
| `` | `` | `` | `` | lens-absent.jpg、lens-model-only.jpg |

## LensModel

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:LensModel=NIKKOR Z 24-70mm f/2.8 S` | `ExifIFD:LensModel=NIKKOR Z 24-70mm f/2.8 S` | `NIKKOR Z 24-70mm f/2.8 S` | `NIKKOR Z 24-70mm f/2.8 S` | make-nikon.jpg、make-nikon-d850.jpg、make-dji.jpg、make-apple.jpg 等 143 张 |
| `ExifIFD:LensModel=FE 24-70mm F2.8 GM II` | `ExifIFD:LensModel=FE 24-70mm F2.8 GM II` | `FE 24-70mm F2.8 GM II` | `FE 24-70mm F2.8 GM II` | make-sony.jpg、make-sony-a9m3.jpg、meter-sony-0.jpg、meter-sony-1.jpg 等 10 张 |
| `ExifIFD:LensModel=RF24-70mm F2.8 L IS USM` | `ExifIFD:LensModel=RF24-70mm F2.8 L IS USM` | `RF24-70mm F2.8 L IS USM` | `RF24-70mm F2.8 L IS USM` | make-canon.jpg、meter-canon-0.jpg、meter-canon-1.jpg、meter-canon-2.jpg 等 9 张 |
| `ExifIFD:LensModel=XF23mmF2 R WR` | `ExifIFD:LensModel=XF23mmF2 R WR` | `XF23mmF2 R WR` | `XF23mmF2 R WR` | make-fuji.jpg、meter-fuji-0.jpg、meter-fuji-1.jpg、meter-fuji-2.jpg 等 9 张 |
| `` | `` | `` | `` | lens-absent.jpg、lens-make-only.jpg |

## FNumber

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:FNumber=2.8` | `ExifIFD:FNumber=2.8` | `2.8` | `2.8` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 156 张 |
| `ExifIFD:FNumber=1.2` | `ExifIFD:FNumber=1.2` | `1.2` | `1.2` | fn-1_2.jpg |
| `ExifIFD:FNumber=1.8` | `ExifIFD:FNumber=1.8` | `1.8` | `1.8` | fn-1_8.jpg |
| `ExifIFD:FNumber=4` | `ExifIFD:FNumber=4.0` | `4.0` | `4` | fn-4.jpg |
| `ExifIFD:FNumber=11` | `ExifIFD:FNumber=11.0` | `11.0` | `11` | fn-11.jpg |
| `ExifIFD:FNumber=16` | `ExifIFD:FNumber=16.0` | `16.0` | `16` | fn-16.jpg |
| `ExifIFD:FNumber=1` | `ExifIFD:FNumber=1.0` | `1.0` | `1` | fn2-1_0.jpg |
| `ExifIFD:FNumber=3.5` | `ExifIFD:FNumber=3.5` | `3.5` | `3.5` | fn2-3_5.jpg |
| `ExifIFD:FNumber=5.6` | `ExifIFD:FNumber=5.6` | `5.6` | `5.6` | fn2-5_6.jpg |
| `ExifIFD:FNumber=8` | `ExifIFD:FNumber=8.0` | `8.0` | `8` | fn2-8.jpg |
| `ExifIFD:FNumber=22` | `ExifIFD:FNumber=22.0` | `22.0` | `22` | fn2-22.jpg |
| `ExifIFD:FNumber=32` | `ExifIFD:FNumber=32.0` | `32.0` | `32` | fn2-32.jpg |
| `ExifIFD:FNumber=0.95` | `ExifIFD:FNumber=0.95` | `0.95` | `0.95` | fn2-0_95.jpg |
| `ExifIFD:FNumber=1.7` | `ExifIFD:FNumber=1.7` | `1.7` | `1.7` | fn2-1_7.jpg |
| `ExifIFD:FNumber=2` | `ExifIFD:FNumber=2.0` | `2.0` | `2` | fn2-2_0.jpg |
| `ExifIFD:FNumber=2.2` | `ExifIFD:FNumber=2.2` | `2.2` | `2.2` | fn2-2_2.jpg |
| `ExifIFD:FNumber=10` | `ExifIFD:FNumber=10.0` | `10.0` | `10` | fn2-10.jpg |
| `ExifIFD:FNumber=14` | `ExifIFD:FNumber=14.0` | `14.0` | `14` | fn2-14.jpg |

## ISO

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:ISO=400` | `ExifIFD:ISO=400` | `400` | `400` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 163 张 |
| `` | `` | `` | `` | iso-absent.jpg、iso2-102400.jpg*、iso2-204800.jpg* |
| `ExifIFD:ISO=100` | `ExifIFD:ISO=100` | `100` | `100` | iso-100.jpg |
| `ExifIFD:ISO=6400` | `ExifIFD:ISO=6400` | `6400` | `6400` | iso-6400.jpg |
| `ExifIFD:ISO=50` | `ExifIFD:ISO=50` | `50` | `50` | iso2-50.jpg |
| `ExifIFD:ISO=320` | `ExifIFD:ISO=320` | `320` | `320` | iso2-320.jpg |
| `ExifIFD:ISO=12800` | `ExifIFD:ISO=12800` | `12800` | `12800` | iso2-12800.jpg |
| `ExifIFD:ISO=51200` | `ExifIFD:ISO=51200` | `51200` | `51200` | iso2-51200.jpg |
| `ExifIFD:ISO=65535` | `ExifIFD:ISO=65535` | `65535` | `65535` | iso2-65535.jpg |

## FocalLength

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:FocalLength=50` | `ExifIFD:FocalLength=50.0 mm` | `50.0 mm (35 mm equivalent: 50.0 mm)` | `50` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 167 张 |
| `ExifIFD:FocalLength=12` | `ExifIFD:FocalLength=12.0 mm` | `12.0 mm (35 mm equivalent: 50.0 mm)` | `12` | fl-12.jpg |
| `ExifIFD:FocalLength=12.5` | `ExifIFD:FocalLength=12.5 mm` | `12.5 mm (35 mm equivalent: 50.0 mm)` | `12` | fl-12_5.jpg |
| `ExifIFD:FocalLength=105.5` | `ExifIFD:FocalLength=105.5 mm` | `105.5 mm (35 mm equivalent: 50.0 mm)` | `105` | fl-105_5.jpg |
| `ExifIFD:FocalLength=50` | `ExifIFD:FocalLength=50.0 mm` | `50.0 mm` | `50` | fl35-absent.jpg、fl35-0.jpg |
| `ExifIFD:FocalLength=50` | `ExifIFD:FocalLength=50.0 mm` | `50.0 mm (35 mm equivalent: 36.0 mm)` | `50` | fl35-36.jpg |

## FocalLengthIn35mmFormat

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:FocalLengthIn35mmFormat=50` | `ExifIFD:FocalLengthIn35mmFormat=50 mm` | `50 mm` | `50` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 170 张 |
| `` | `` | `` | `50` | fl35-absent.jpg |
| `ExifIFD:FocalLengthIn35mmFormat=0` | `ExifIFD:FocalLengthIn35mmFormat=0 mm` | `0 mm` | `0` | fl35-0.jpg |
| `ExifIFD:FocalLengthIn35mmFormat=36` | `ExifIFD:FocalLengthIn35mmFormat=36 mm` | `36 mm` | `36` | fl35-36.jpg |

## ExposureTime

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:ExposureTime=0.008` | `ExifIFD:ExposureTime=1/125` | `1/125` | `1/125` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 146 张 |
| `ExifIFD:ExposureTime=0.000125` | `ExifIFD:ExposureTime=1/8000` | `1/8000` | `1/8000` | et-1_8000.jpg、et2-0_000125.jpg |
| `ExifIFD:ExposureTime=0.004` | `ExifIFD:ExposureTime=1/250` | `1/250` | `1/250` | et-1_250.jpg |
| `ExifIFD:ExposureTime=0.01666666667` | `ExifIFD:ExposureTime=1/60` | `1/60` | `1/60` | et-1_60.jpg |
| `ExifIFD:ExposureTime=0.3` | `ExifIFD:ExposureTime=0.3` | `0.3` | `0.3` | et-0_3.jpg |
| `ExifIFD:ExposureTime=1` | `ExifIFD:ExposureTime=1` | `1` | `1` | et-1.jpg |
| `ExifIFD:ExposureTime=2.5` | `ExifIFD:ExposureTime=2.5` | `2.5` | `2.5` | et-2_5.jpg |
| `ExifIFD:ExposureTime=30` | `ExifIFD:ExposureTime=30` | `30` | `30` | et-30.jpg |
| `ExifIFD:ExposureTime=0.25` | `ExifIFD:ExposureTime=1/4` | `1/4` | `1/4` | et2-0_25.jpg |
| `ExifIFD:ExposureTime=0.2500100004` | `ExifIFD:ExposureTime=0.3` | `0.3` | `0.3` | et2-0_25001.jpg |
| `ExifIFD:ExposureTime=0.24` | `ExifIFD:ExposureTime=1/4` | `1/4` | `1/4` | et2-0_24.jpg |
| `ExifIFD:ExposureTime=0.2` | `ExifIFD:ExposureTime=1/5` | `1/5` | `1/5` | et2-0_2.jpg |
| `ExifIFD:ExposureTime=0.142857` | `ExifIFD:ExposureTime=1/7` | `1/7` | `1/7` | et2-0_142857.jpg |
| `ExifIFD:ExposureTime=0.1` | `ExifIFD:ExposureTime=1/10` | `1/10` | `1/10` | et2-0_1.jpg |
| `ExifIFD:ExposureTime=0.06666667` | `ExifIFD:ExposureTime=1/15` | `1/15` | `1/15` | et2-0_06666667.jpg |
| `ExifIFD:ExposureTime=0.03333333` | `ExifIFD:ExposureTime=1/30` | `1/30` | `1/30` | et2-0_03333333.jpg |
| `ExifIFD:ExposureTime=0.0125` | `ExifIFD:ExposureTime=1/80` | `1/80` | `1/80` | et2-0_0125.jpg |
| `ExifIFD:ExposureTime=0.00625` | `ExifIFD:ExposureTime=1/160` | `1/160` | `1/160` | et2-0_00625.jpg |
| `ExifIFD:ExposureTime=0.002` | `ExifIFD:ExposureTime=1/500` | `1/500` | `1/500` | et2-0_002.jpg |
| `ExifIFD:ExposureTime=0.0003333329997` | `ExifIFD:ExposureTime=1/3000` | `1/3000` | `1/3000` | et2-0_000333333.jpg |
| `ExifIFD:ExposureTime=0.5` | `ExifIFD:ExposureTime=0.5` | `0.5` | `0.5` | et2-0_5.jpg |
| `ExifIFD:ExposureTime=0.3333333333` | `ExifIFD:ExposureTime=0.3` | `0.3` | `0.3` | et2-0_3333333333.jpg |
| `ExifIFD:ExposureTime=0.4` | `ExifIFD:ExposureTime=0.4` | `0.4` | `0.4` | et2-0_4.jpg |
| `ExifIFD:ExposureTime=0.7` | `ExifIFD:ExposureTime=0.7` | `0.7` | `0.7` | et2-0_7.jpg |
| `ExifIFD:ExposureTime=1.3` | `ExifIFD:ExposureTime=1.3` | `1.3` | `1.3` | et2-1_3.jpg |
| `ExifIFD:ExposureTime=1.6` | `ExifIFD:ExposureTime=1.6` | `1.6` | `1.6` | et2-1_6.jpg |
| `ExifIFD:ExposureTime=4` | `ExifIFD:ExposureTime=4` | `4` | `4` | et2-4.jpg |

## DateTimeOriginal

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:DateTimeOriginal=2024:01:02 03:04:05` | `ExifIFD:DateTimeOriginal=2024:01:02 03:04:05` | `2024:01:02 03:04:05` | `2024/01/02 03:04:05` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 162 张 |
| `ExifIFD:DateTimeOriginal=0000:00:00 00:00:00` | `ExifIFD:DateTimeOriginal=0000:00:00 00:00:00` | `0000:00:00 00:00:00` | `` | date-zero.jpg |
| `ExifIFD:DateTimeOriginal=    :  :     :  :  ` | `ExifIFD:DateTimeOriginal=    :  :     :  :  ` | `:  :     :  :` | `:  :     :  :` | date-blank.jpg |
| `ExifIFD:DateTimeOriginal=2024:01:02` | `ExifIFD:DateTimeOriginal=2024:01:02` | `2024:01:02` | `2024:01:02` | date-dateonly.jpg |
| `ExifIFD:DateTimeOriginal=2024:01:02 03:04:05` | `ExifIFD:DateTimeOriginal=2024:01:02 03:04:05` | `2024:01:02 03:04:05.16` | `2024/01/02 03:04:05` | date-subsec.jpg |
| `ExifIFD:DateTimeOriginal=2024:01:02 03:04:05` | `ExifIFD:DateTimeOriginal=2024:01:02 03:04:05` | `2024:01:02 03:04:05+08:00` | `2024/01/02 03:04:05` | date-tz.jpg |
| `ExifIFD:DateTimeOriginal=2024:02:29 12:00:00` | `ExifIFD:DateTimeOriginal=2024:02:29 12:00:00` | `2024:02:29 12:00:00` | `2024/02/29 12:00:00` | date2-leap-ok.jpg |
| `ExifIFD:DateTimeOriginal=2023:02:29 12:00:00` | `ExifIFD:DateTimeOriginal=2023:02:29 12:00:00` | `2023:02:29 12:00:00` | `2023/03/01 12:00:00` | date2-leap-bad.jpg |
| `ExifIFD:DateTimeOriginal=2024:01:02 24:00:00` | `ExifIFD:DateTimeOriginal=2024:01:02 24:00:00` | `2024:01:02 24:00:00` | `2024/01/03 00:00:00` | date2-hour24.jpg |
| `ExifIFD:DateTimeOriginal=2024:13:01 10:00:00` | `ExifIFD:DateTimeOriginal=2024:13:01 10:00:00` | `2024:13:01 10:00:00` | `` | date2-month13.jpg |
| `ExifIFD:DateTimeOriginal=2024:01:02 23:59:60` | `ExifIFD:DateTimeOriginal=2024:01:02 23:59:60` | `2024:01:02 23:59:60` | `` | date2-second60.jpg |
| `ExifIFD:DateTimeOriginal=1999:12:31 23:59:59` | `ExifIFD:DateTimeOriginal=1999:12:31 23:59:59` | `1999:12:31 23:59:59` | `1999/12/31 23:59:59` | date2-last-second.jpg |

## ExposureCompensation

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:ExposureCompensation=0` | `ExifIFD:ExposureCompensation=0` | `0` | `0` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 153 张 |
| `ExifIFD:ExposureCompensation=-2` | `ExifIFD:ExposureCompensation=-2` | `-2` | `-2` | ec-m2.jpg |
| `ExifIFD:ExposureCompensation=-1.7` | `ExifIFD:ExposureCompensation=-1.7` | `-1.7` | `-1.7` | ec-m1_7.jpg |
| `ExifIFD:ExposureCompensation=-1` | `ExifIFD:ExposureCompensation=-1` | `-1` | `-1` | ec-m1.jpg |
| `ExifIFD:ExposureCompensation=-0.3` | `ExifIFD:ExposureCompensation=-0.3` | `-0.3` | `-0.3` | ec-m0_3.jpg |
| `ExifIFD:ExposureCompensation=0.3` | `ExifIFD:ExposureCompensation=+0.3` | `+0.3` | `+0.3` | ec-p0_3.jpg |
| `ExifIFD:ExposureCompensation=1` | `ExifIFD:ExposureCompensation=+1` | `+1` | `+1` | ec-p1.jpg |
| `ExifIFD:ExposureCompensation=1.7` | `ExifIFD:ExposureCompensation=+1.7` | `+1.7` | `+1.7` | ec-p1_7.jpg |
| `ExifIFD:ExposureCompensation=2` | `ExifIFD:ExposureCompensation=+2` | `+2` | `+2` | ec-p2.jpg |
| `ExifIFD:ExposureCompensation=0.3333333333` | `ExifIFD:ExposureCompensation=+1/3` | `+1/3` | `+1/3` | ec2-1_3.jpg |
| `ExifIFD:ExposureCompensation=0.6666666667` | `ExifIFD:ExposureCompensation=+2/3` | `+2/3` | `+2/3` | ec2-2_3.jpg |
| `ExifIFD:ExposureCompensation=1.333333333` | `ExifIFD:ExposureCompensation=+4/3` | `+4/3` | `+4/3` | ec2-4_3.jpg |
| `ExifIFD:ExposureCompensation=1.666666667` | `ExifIFD:ExposureCompensation=+5/3` | `+5/3` | `+5/3` | ec2-5_3.jpg |
| `ExifIFD:ExposureCompensation=-0.3333333333` | `ExifIFD:ExposureCompensation=-1/3` | `-1/3` | `-1/3` | ec2-m1_3.jpg |
| `ExifIFD:ExposureCompensation=-0.6666666667` | `ExifIFD:ExposureCompensation=-2/3` | `-2/3` | `-2/3` | ec2-m2_3.jpg |
| `ExifIFD:ExposureCompensation=0.5` | `ExifIFD:ExposureCompensation=+1/2` | `+1/2` | `+1/2` | ec2-1_2.jpg |
| `ExifIFD:ExposureCompensation=1.5` | `ExifIFD:ExposureCompensation=+3/2` | `+3/2` | `+3/2` | ec2-3_2.jpg |
| `ExifIFD:ExposureCompensation=-0.5` | `ExifIFD:ExposureCompensation=-1/2` | `-1/2` | `-1/2` | ec2-m1_2.jpg |
| `ExifIFD:ExposureCompensation=0.25` | `ExifIFD:ExposureCompensation=+0.25` | `+0.25` | `+0.25` | ec2-1_4.jpg |
| `ExifIFD:ExposureCompensation=0.1666666667` | `ExifIFD:ExposureCompensation=+0.167` | `+0.167` | `+0.167` | ec2-1_6.jpg |
| `ExifIFD:ExposureCompensation=2.333333333` | `ExifIFD:ExposureCompensation=+7/3` | `+7/3` | `+7/3` | ec2-7_3.jpg |

## WhiteBalance

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:WhiteBalance=0` | `ExifIFD:WhiteBalance=Auto` | `Auto` | `Auto` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 171 张 |
| `ExifIFD:WhiteBalance=1` | `ExifIFD:WhiteBalance=Manual` | `Manual` | `手动` | wb-1.jpg |
| `ExifIFD:WhiteBalance=2` | `ExifIFD:WhiteBalance=Unknown (2)` | `Unknown (2)` | `Unknown (2)` | wb-2.jpg |

## ExposureProgram

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:ExposureProgram=1` | `ExifIFD:ExposureProgram=Manual` | `Manual` | `M` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 164 张 |
| `ExifIFD:ExposureProgram=0` | `ExifIFD:ExposureProgram=Not Defined` | `Not Defined` | `Auto` | eprog-0.jpg |
| `ExifIFD:ExposureProgram=2` | `ExifIFD:ExposureProgram=Program AE` | `Program AE` | `P` | eprog-2.jpg |
| `ExifIFD:ExposureProgram=3` | `ExifIFD:ExposureProgram=Aperture-priority AE` | `Aperture-priority AE` | `A` | eprog-3.jpg |
| `ExifIFD:ExposureProgram=4` | `ExifIFD:ExposureProgram=Shutter speed priority AE` | `Shutter speed priority AE` | `S` | eprog-4.jpg |
| `ExifIFD:ExposureProgram=5` | `ExifIFD:ExposureProgram=Creative (Slow speed)` | `Creative (Slow speed)` | `C` | eprog-5.jpg |
| `ExifIFD:ExposureProgram=6` | `ExifIFD:ExposureProgram=Action (High speed)` | `Action (High speed)` | `A` | eprog-6.jpg |
| `ExifIFD:ExposureProgram=7` | `ExifIFD:ExposureProgram=Portrait` | `Portrait` | `P` | eprog-7.jpg |
| `ExifIFD:ExposureProgram=8` | `ExifIFD:ExposureProgram=Landscape` | `Landscape` | `L` | eprog-8.jpg |
| `ExifIFD:ExposureProgram=9` | `ExifIFD:ExposureProgram=Bulb` | `Bulb` | `B` | eprog-9.jpg |

## MeteringMode

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `（全空，遗留返回 null）` | noexif.jpg |
| `ExifIFD:MeteringMode=5` | `ExifIFD:MeteringMode=Multi-segment` | `Multi-segment` | `评价测光` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 145 张 |
| `ExifIFD:MeteringMode=0` | `ExifIFD:MeteringMode=Unknown` | `Unknown` | `` | meter-nikon-0.jpg、meter-sony-0.jpg、meter-canon-0.jpg、meter-fuji-0.jpg |
| `ExifIFD:MeteringMode=1` | `ExifIFD:MeteringMode=Average` | `Average` | `平均测光` | meter-nikon-1.jpg、meter-sony-1.jpg、meter-canon-1.jpg、meter-fuji-1.jpg |
| `ExifIFD:MeteringMode=2` | `ExifIFD:MeteringMode=Center-weighted average` | `Center-weighted average` | `` | meter-nikon-2.jpg、meter-sony-2.jpg、meter-canon-2.jpg、meter-fuji-2.jpg |
| `ExifIFD:MeteringMode=3` | `ExifIFD:MeteringMode=Spot` | `Spot` | `点测光` | meter-nikon-3.jpg、meter-sony-3.jpg、meter-canon-3.jpg、meter-fuji-3.jpg |
| `ExifIFD:MeteringMode=4` | `ExifIFD:MeteringMode=Multi-spot` | `Multi-spot` | `` | meter-nikon-4.jpg、meter-sony-4.jpg、meter-canon-4.jpg、meter-fuji-4.jpg |
| `ExifIFD:MeteringMode=6` | `ExifIFD:MeteringMode=Partial` | `Partial` | `局部测光` | meter-nikon-6.jpg、meter-sony-6.jpg、meter-canon-6.jpg、meter-fuji-6.jpg |
| `ExifIFD:MeteringMode=7` | `ExifIFD:MeteringMode=Unknown (7)` | `Unknown (7)` | `` | meter-nikon-7.jpg、meter-sony-7.jpg、meter-canon-7.jpg、meter-fuji-7.jpg |

## Orientation

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `` | `input.orientation=1` | noexif.jpg |
| `IFD0:Orientation=1` | `IFD0:Orientation=Horizontal (normal)` | `Horizontal (normal)` | `input.orientation=1` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 166 张 |
| `IFD0:Orientation=2` | `IFD0:Orientation=Mirror horizontal` | `Mirror horizontal` | `input.orientation=2` | ori-2.jpg |
| `IFD0:Orientation=3` | `IFD0:Orientation=Rotate 180` | `Rotate 180` | `input.orientation=3` | ori-3.jpg |
| `IFD0:Orientation=4` | `IFD0:Orientation=Mirror vertical` | `Mirror vertical` | `input.orientation=4` | ori-4.jpg |
| `IFD0:Orientation=5` | `IFD0:Orientation=Mirror horizontal and rotate 270 CW` | `Mirror horizontal and rotate 270 CW` | `input.orientation=5` | ori-5.jpg |
| `IFD0:Orientation=6` | `IFD0:Orientation=Rotate 90 CW` | `Rotate 90 CW` | `input.orientation=6` | ori-6.jpg |
| `IFD0:Orientation=7` | `IFD0:Orientation=Mirror horizontal and rotate 90 CW` | `Mirror horizontal and rotate 90 CW` | `input.orientation=7` | ori-7.jpg |
| `IFD0:Orientation=8` | `IFD0:Orientation=Rotate 270 CW` | `Rotate 270 CW` | `input.orientation=8` | ori-8.jpg |

## XResolution

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `JFIF:XResolution=1` | `JFIF:XResolution=1` | `1` | `input.density=72` | noexif.jpg |
| `JFIF:XResolution=72 | IFD0:XResolution=72` | `JFIF:XResolution=72 | IFD0:XResolution=72` | `72` | `input.density=72` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 159 张 |
| `JFIF:XResolution=300 | IFD0:XResolution=300` | `JFIF:XResolution=300 | IFD0:XResolution=300` | `300` | `input.density=300` | res-300.jpg、dens-xy.jpg |
| `JFIF:XResolution=1 | IFD0:XResolution=1` | `JFIF:XResolution=1 | IFD0:XResolution=1` | `1` | `input.density=None` | res-absent.jpg、dens-u1-x1.jpg |
| `JFIF:XResolution=72 | IFD0:XResolution=72` | `JFIF:XResolution=72 | IFD0:XResolution=72` | `72` | `input.density=1829` | unit-1.jpg、dens-u1-y1.jpg |
| `JFIF:XResolution=72 | IFD0:XResolution=72` | `JFIF:XResolution=72 | IFD0:XResolution=72` | `72` | `input.density=183` | unit-3.jpg |
| `JFIF:XResolution=100 | IFD0:XResolution=100` | `JFIF:XResolution=100 | IFD0:XResolution=100` | `100` | `input.density=2540` | dens-u1-100.jpg |
| `JFIF:XResolution=300 | IFD0:XResolution=300` | `JFIF:XResolution=300 | IFD0:XResolution=300` | `300` | `input.density=7620` | dens-u1-300.jpg |
| `JFIF:XResolution=2 | IFD0:XResolution=2` | `JFIF:XResolution=2 | IFD0:XResolution=2` | `2` | `input.density=51` | dens-u1-2.jpg |
| `JFIF:XResolution=100 | IFD0:XResolution=100` | `JFIF:XResolution=100 | IFD0:XResolution=100` | `100` | `input.density=254` | dens-u3-100.jpg |
| `JFIF:XResolution=300 | IFD0:XResolution=300` | `JFIF:XResolution=300 | IFD0:XResolution=300` | `300` | `input.density=762` | dens-u3-300.jpg |
| `JFIF:XResolution=73 | IFD0:XResolution=72.5` | `JFIF:XResolution=73 | IFD0:XResolution=72.5` | `72.5` | `input.density=73` | dens-u2-72_5.jpg |
| `JFIF:XResolution=300 | IFD0:XResolution=300.4` | `JFIF:XResolution=300 | IFD0:XResolution=300.4` | `300.4` | `input.density=300` | dens-u2-300_4.jpg |

## YResolution

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `JFIF:YResolution=1` | `JFIF:YResolution=1` | `1` | `input.density=72` | noexif.jpg |
| `JFIF:YResolution=72 | IFD0:YResolution=72` | `JFIF:YResolution=72 | IFD0:YResolution=72` | `72` | `input.density=72` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 158 张 |
| `JFIF:YResolution=300 | IFD0:YResolution=300` | `JFIF:YResolution=300 | IFD0:YResolution=300` | `300` | `input.density=300` | res-300.jpg |
| `JFIF:YResolution=1 | IFD0:YResolution=1` | `JFIF:YResolution=1 | IFD0:YResolution=1` | `1` | `input.density=None` | res-absent.jpg |
| `JFIF:YResolution=72 | IFD0:YResolution=72` | `JFIF:YResolution=72 | IFD0:YResolution=72` | `72` | `input.density=1829` | unit-1.jpg |
| `JFIF:YResolution=72 | IFD0:YResolution=72` | `JFIF:YResolution=72 | IFD0:YResolution=72` | `72` | `input.density=183` | unit-3.jpg |
| `JFIF:YResolution=100 | IFD0:YResolution=100` | `JFIF:YResolution=100 | IFD0:YResolution=100` | `100` | `input.density=2540` | dens-u1-100.jpg |
| `JFIF:YResolution=300 | IFD0:YResolution=300` | `JFIF:YResolution=300 | IFD0:YResolution=300` | `300` | `input.density=7620` | dens-u1-300.jpg |
| `JFIF:YResolution=2 | IFD0:YResolution=2` | `JFIF:YResolution=2 | IFD0:YResolution=2` | `2` | `input.density=51` | dens-u1-2.jpg |
| `JFIF:YResolution=100 | IFD0:YResolution=100` | `JFIF:YResolution=100 | IFD0:YResolution=100` | `100` | `input.density=254` | dens-u3-100.jpg |
| `JFIF:YResolution=300 | IFD0:YResolution=300` | `JFIF:YResolution=300 | IFD0:YResolution=300` | `300` | `input.density=762` | dens-u3-300.jpg |
| `JFIF:YResolution=73 | IFD0:YResolution=72.5` | `JFIF:YResolution=73 | IFD0:YResolution=72.5` | `72.5` | `input.density=73` | dens-u2-72_5.jpg |
| `JFIF:YResolution=300 | IFD0:YResolution=300.4` | `JFIF:YResolution=300 | IFD0:YResolution=300.4` | `300.4` | `input.density=300` | dens-u2-300_4.jpg |
| `JFIF:YResolution=72 | IFD0:YResolution=72` | `JFIF:YResolution=72 | IFD0:YResolution=72` | `72` | `input.density=300` | dens-xy.jpg |
| `JFIF:YResolution=300 | IFD0:YResolution=300` | `JFIF:YResolution=300 | IFD0:YResolution=300` | `300` | `input.density=72` | dens-yx.jpg |
| `JFIF:YResolution=72 | IFD0:YResolution=72` | `JFIF:YResolution=72 | IFD0:YResolution=72` | `72` | `input.density=None` | dens-u1-x1.jpg |
| `JFIF:YResolution=1 | IFD0:YResolution=1` | `JFIF:YResolution=1 | IFD0:YResolution=1` | `1` | `input.density=1829` | dens-u1-y1.jpg |

## ResolutionUnit

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `JFIF:ResolutionUnit=0` | `JFIF:ResolutionUnit=None` | `None` | `input.density=72` | noexif.jpg |
| `JFIF:ResolutionUnit=2 | IFD0:ResolutionUnit=2` | `JFIF:ResolutionUnit=cm | IFD0:ResolutionUnit=inches` | `inches` | `input.density=72` | make-nikon.jpg、make-sony.jpg、make-canon.jpg、make-fuji.jpg 等 159 张 |
| `JFIF:ResolutionUnit=2 | IFD0:ResolutionUnit=2` | `JFIF:ResolutionUnit=cm | IFD0:ResolutionUnit=inches` | `inches` | `input.density=300` | res-300.jpg、dens-u2-300_4.jpg、dens-xy.jpg |
| `JFIF:ResolutionUnit=0 | IFD0:ResolutionUnit=1` | `JFIF:ResolutionUnit=None | IFD0:ResolutionUnit=None` | `None` | `input.density=None` | res-absent.jpg |
| `JFIF:ResolutionUnit=1 | IFD0:ResolutionUnit=1` | `JFIF:ResolutionUnit=inches | IFD0:ResolutionUnit=None` | `None` | `input.density=1829` | unit-1.jpg、dens-u1-y1.jpg |
| `JFIF:ResolutionUnit=3 | IFD0:ResolutionUnit=3` | `JFIF:ResolutionUnit=Unknown (3) | IFD0:ResolutionUnit=cm` | `cm` | `input.density=183` | unit-3.jpg |
| `JFIF:ResolutionUnit=1 | IFD0:ResolutionUnit=1` | `JFIF:ResolutionUnit=inches | IFD0:ResolutionUnit=None` | `None` | `input.density=2540` | dens-u1-100.jpg |
| `JFIF:ResolutionUnit=1 | IFD0:ResolutionUnit=1` | `JFIF:ResolutionUnit=inches | IFD0:ResolutionUnit=None` | `None` | `input.density=7620` | dens-u1-300.jpg |
| `JFIF:ResolutionUnit=1 | IFD0:ResolutionUnit=1` | `JFIF:ResolutionUnit=inches | IFD0:ResolutionUnit=None` | `None` | `input.density=51` | dens-u1-2.jpg |
| `JFIF:ResolutionUnit=3 | IFD0:ResolutionUnit=3` | `JFIF:ResolutionUnit=Unknown (3) | IFD0:ResolutionUnit=cm` | `cm` | `input.density=254` | dens-u3-100.jpg |
| `JFIF:ResolutionUnit=3 | IFD0:ResolutionUnit=3` | `JFIF:ResolutionUnit=Unknown (3) | IFD0:ResolutionUnit=cm` | `cm` | `input.density=762` | dens-u3-300.jpg |
| `JFIF:ResolutionUnit=2 | IFD0:ResolutionUnit=2` | `JFIF:ResolutionUnit=cm | IFD0:ResolutionUnit=inches` | `inches` | `input.density=73` | dens-u2-72_5.jpg |
| `JFIF:ResolutionUnit=1 | IFD0:ResolutionUnit=1` | `JFIF:ResolutionUnit=inches | IFD0:ResolutionUnit=None` | `None` | `input.density=None` | dens-u1-x1.jpg |

## ImageWidth

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `400` | `input.ImageWidth=None` | noexif.jpg、make-nikon.jpg、make-sony.jpg、make-canon.jpg 等 174 张 |

## ImageHeight

| 原始值 | 打印串 | 遗留看到的 | 遗留最终输出 | 图片 |
|---|---|---|---|---|
| `` | `` | `300` | `input.ImageHeight=None` | noexif.jpg、make-nikon.jpg、make-sony.jpg、make-canon.jpg 等 174 张 |

