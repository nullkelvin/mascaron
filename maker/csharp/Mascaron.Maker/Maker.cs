// Turn a portrait photo into an animated 3D face made of dots.
//
//   var face = Maker.Make("portrait.jpg", new MakerOptions { Eyes = "blue" });
//   File.WriteAllBytes("ana.masc", face.Masc);
//
// With the player: new Player(Face.Read(face.Masc))
//
// Copyright 2026 The Mascaron authors. Apache License 2.0
#nullable enable
using System;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;

namespace Mascaron
{
    /// <summary>What the face should be like. The defaults are right for most photos.</summary>
    public sealed class MakerOptions
    {
        /// <summary>Name of the face.</summary>
        public string Name { get; set; } = "face";
        /// <summary>Which face, if the photo has several; 1 is the biggest.</summary>
        public int Face { get; set; } = 1;
        /// <summary>blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5. As in the photo if null.</summary>
        public string? Eyes { get; set; }
        /// <summary>Size of the nose in small steps from -6 to 6.</summary>
        public int Nose { get; set; }
        /// <summary>Roughly how many visible dots, from 4,000 to 60,000.</summary>
        public int Dots { get; set; } = 14000;
        /// <summary>Don't paint skin over hair that falls on the face.</summary>
        public bool KeepHair { get; set; }
        /// <summary>Keep the photo's expression as the resting face.</summary>
        public bool KeepExpression { get; set; }
        /// <summary>Go on even if the photo doesn't look suitable.</summary>
        public bool Force { get; set; }

        internal string Lines()
        {
            var name = (Name ?? "").Replace('\r', ' ').Replace('\n', ' ');
            FormattableString lines = $"name={name}\nface={Face}\nnose={Nose}\ndots={Dots}\nkeep_hair={(KeepHair ? 1 : 0)}\nkeep_expression={(KeepExpression ? 1 : 0)}\nforce={(Force ? 1 : 0)}\n";
            return FormattableString.Invariant(lines) + (Eyes == null ? "" : $"eyes={Eyes}\n");
        }
    }

    /// <summary>A finished face.</summary>
    public sealed class MadeFace
    {
        internal MadeFace(byte[] masc) => Masc = masc;
        /// <summary>The bytes of a .masc file: save them, or hand them to Face.Read of the player.</summary>
        public byte[] Masc { get; }
        /// <summary>How many dots there are.</summary>
        public int Dots { get; internal set; }
        /// <summary>Height of the face in the photo, in pixels. 300 or more looks best.</summary>
        public int Height { get; internal set; }
        /// <summary>What was done to the photo, such as "took out the smile".</summary>
        public IReadOnlyList<string> Changes { get; internal set; } = Array.Empty<string>();
        /// <summary>What could be better, for whoever chose the photo.</summary>
        public IReadOnlyList<string> Notes { get; internal set; } = Array.Empty<string>();
    }

    /// <summary>Why a photo can't be turned into a face, in words for whoever chose the photo.</summary>
    public sealed class MakerException : Exception
    {
        internal MakerException(string message, bool canForce) : base(message) => CanForce = canForce;
        /// <summary>Whether the option Force would make a face anyway.</summary>
        public bool CanForce { get; }
    }

    /// <summary>Turns photos into faces. The same photo and options always give the same bytes.</summary>
    public static class Maker
    {
        /// <summary>Turn a photo into a face. <paramref name="photo"/>: the bytes of a JPEG, PNG or WebP file. Takes a few seconds, so an app with a window uses <see cref="MakeAsync(byte[], MakerOptions?)"/>.</summary>
        public static MadeFace Make(byte[] photo, MakerOptions? options = null) => Run(photo ?? throw new ArgumentNullException(nameof(photo)), 0, 0, options);

        /// <summary>Turn a photo file into a face, named after the file if the options have no name.</summary>
        public static MadeFace Make(string path, MakerOptions? options = null) => Make(File.ReadAllBytes(path), options ?? new MakerOptions { Name = Path.GetFileNameWithoutExtension(path) });

        /// <summary>The same in the background.</summary>
        public static Task<MadeFace> MakeAsync(byte[] photo, MakerOptions? options = null) => Task.Run(() => Make(photo, options));

        /// <summary>The same in the background.</summary>
        public static Task<MadeFace> MakeAsync(string path, MakerOptions? options = null) => Task.Run(() => Make(path, options));

        /// <summary>The same for pixels: 4 bytes each (red, green, blue, alpha), row by row, upright and in sRGB.</summary>
        public static MadeFace MakeFromPixels(ReadOnlySpan<byte> rgba, int width, int height, MakerOptions? options = null)
        {
            if (width < 1 || height < 1 || rgba.Length != (long)width * height * 4) throw new ArgumentException("Pixels need width x height x 4 bytes", nameof(rgba));
            return Run(rgba, width, height, options);
        }

        static MadeFace Run(ReadOnlySpan<byte> photo, int width, int height, MakerOptions? options)
        {
            var (ok, masc, text) = Core.Make(photo, (uint)width, (uint)height, (options ?? new MakerOptions()).Lines());
            var face = new MadeFace(masc);
            List<string> changes = new List<string>(), notes = new List<string>();
            string trouble = "";
            var force = false;
            foreach (var line in text.Split('\n'))
            {
                var at = line.IndexOf('=');
                if (at < 0) continue;
                var value = line.Substring(at + 1);
                switch (line.Substring(0, at))
                {
                    case "dots": face.Dots = int.Parse(value); break;
                    case "height": face.Height = int.Parse(value); break;
                    case "change": changes.Add(value); break;
                    case "note": notes.Add(value); break;
                    case "trouble": trouble = value; break;
                    case "force": force = value == "1"; break;
                }
            }
            if (!ok) throw new MakerException(trouble, force);
            face.Changes = changes;
            face.Notes = notes;
            return face;
        }
    }
}
