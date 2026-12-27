using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography.X509Certificates;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Threading.Tasks;
using System.Windows.Forms;
using Microsoft.Win32;

namespace StormPs4PkgSender.Installer
{
    public sealed class VolumetricButton : Button
    {
        public Color PrimaryColor { get; set; } = Color.FromArgb(139, 92, 246);
        public Color PrimaryButtonTop { get; set; } = Color.FromArgb(124, 58, 237);
        public Color PrimaryButtonBot { get; set; } = Color.FromArgb(109, 40, 217);
        public Color SecondaryColor { get; set; } = Color.FromArgb(6, 182, 212);
        public bool IsPrimary { get; set; } = false;
        public bool IsDayTheme { get; set; } = false;
        private bool _hover = false;
        private bool _pressed = false;

        public VolumetricButton()
        {
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
            FlatStyle = FlatStyle.Flat;
            FlatAppearance.BorderSize = 0;
            UseMnemonic = false;
            Cursor = Cursors.Hand;
        }

        protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { _hover = false; _pressed = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnMouseDown(MouseEventArgs mevent) { _pressed = true; Invalidate(); base.OnMouseDown(mevent); }
        protected override void OnMouseUp(MouseEventArgs mevent) { _pressed = false; Invalidate(); base.OnMouseUp(mevent); }

        protected override void OnPaint(PaintEventArgs pevent)
        {
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(13, 11, 24)));

            int offset = _pressed ? 2 : (_hover ? -1 : 0);
            Rectangle rect = new Rectangle(1, 2 + Math.Max(0, offset), Width - 3, Height - 5);
            using var path = InstallerForm.GetRoundedRectPath(rect, 9);

            if (!_pressed)
            {
                Rectangle shadowRect = new Rectangle(1, 4, Width - 3, Height - 5);
                using var shadowPath = InstallerForm.GetRoundedRectPath(shadowRect, 9);
                using var shadowBrush = new SolidBrush(IsDayTheme ? Color.FromArgb(32, 15, 23, 42) : Color.FromArgb(140, 0, 0, 0));
                g.FillPath(shadowBrush, shadowPath);
            }

            Color c1;
            Color c2;
            Color textFg;
            Color borderCol;
            if (IsPrimary)
            {
                c1 = PrimaryButtonTop;
                c2 = PrimaryButtonBot;
                // STORM HYPER VELVET 2.0.0: harmonized jewel buttons strictly use uniform white text (#ffffff, >=4.5:1)
                textFg = Color.White;
                borderCol = Color.FromArgb(_hover ? 165 : 92, 255, 255, 255);
            }
            else if (IsDayTheme)
            {
                c1 = _hover ? Color.FromArgb(241, 245, 249) : Color.White;
                c2 = _hover ? Color.FromArgb(226, 232, 240) : Color.FromArgb(238, 242, 249);
                textFg = Color.FromArgb(15, 23, 42);
                borderCol = _hover ? PrimaryColor : Color.FromArgb(148, 163, 184);
            }
            else
            {
                c1 = Color.FromArgb(_hover ? 52 : 38, _hover ? 42 : 31, _hover ? 90 : 68);
                c2 = Color.FromArgb(23, 19, 43);
                textFg = ForeColor;
                borderCol = Color.FromArgb(_hover ? 135 : 77, 218, 206, 255);
            }

            using (var grad = new LinearGradientBrush(rect, c1, c2, 135f))
            {
                g.FillPath(grad, path);
            }
            using (var topPen = new Pen(borderCol, 1.0f))
            {
                g.DrawPath(topPen, path);
            }

            var flags = TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix;
            if (RightToLeft == RightToLeft.Yes) flags |= TextFormatFlags.RightToLeft;
            TextRenderer.DrawText(g, Text, Font, rect, Enabled ? textFg : Color.FromArgb(148, 163, 184), flags);
        }
    }

    public sealed class StormCheckBox : CheckBox
    {
        public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
        public Color InputBackColor { get; set; } = Color.FromArgb(24, 20, 44);
        public bool IsDayTheme { get; set; } = false;
        private bool _hover = false;

        public StormCheckBox()
        {
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
            AutoSize = false;
            Height = 26;
            Width = 784;
            UseMnemonic = false;
            Cursor = Cursors.Hand;
        }

        protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnCheckedChanged(EventArgs e) { Invalidate(); base.OnCheckedChanged(e); }

        protected override void OnPaint(PaintEventArgs pevent)
        {
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(13, 11, 24)));

            int boxSize = 16;
            int by = (Height - boxSize) / 2;
            bool rtl = RightToLeft == RightToLeft.Yes;
            var boxRect = rtl ? new Rectangle(Width - boxSize - 2, by, boxSize, boxSize) : new Rectangle(1, by, boxSize, boxSize);
            using var boxPath = InstallerForm.GetRoundedRectPath(boxRect, 3);

            // Solid accent square with zero checkmarks (STORM Law)
            if (Checked)
            {
                using var fill = new SolidBrush(AccentColor);
                g.FillPath(fill, boxPath);
                using var topPen = new Pen(Color.FromArgb(95, 255, 255, 255), 1f);
                g.DrawPath(topPen, boxPath);
            }
            else
            {
                Color bg = IsDayTheme ? Color.White : InputBackColor;
                Color border = _hover ? AccentColor : (IsDayTheme ? Color.FromArgb(100, 116, 139) : Color.FromArgb(148, 136, 188));
                using var fill = new SolidBrush(bg);
                g.FillPath(fill, boxPath);
                using var pen = new Pen(border, 1.5f);
                g.DrawPath(pen, boxPath);
            }

            var textRect = rtl
                ? new Rectangle(2, 0, Math.Max(10, Width - boxSize - 12), Height)
                : new Rectangle(boxSize + 10, 0, Math.Max(10, Width - boxSize - 12), Height);
            var flags = TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | (rtl ? (TextFormatFlags.Right | TextFormatFlags.RightToLeft) : TextFormatFlags.Left);
            TextRenderer.DrawText(g, Text, Font, textRect, ForeColor, flags);
        }
    }

    public sealed class StormRadioButton : RadioButton
    {
        public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
        public Color InputBackColor { get; set; } = Color.FromArgb(24, 20, 44);
        public bool IsDayTheme { get; set; } = false;
        private bool _hover = false;

        public StormRadioButton()
        {
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
            AutoSize = false;
            Height = 24;
            Width = 784;
            UseMnemonic = false;
            Cursor = Cursors.Hand;
        }

        protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnCheckedChanged(EventArgs e) { Invalidate(); base.OnCheckedChanged(e); }

        protected override void OnPaint(PaintEventArgs pevent)
        {
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(13, 11, 24)));

            int size = 16;
            int cy = (Height - size) / 2;
            bool rtl = RightToLeft == RightToLeft.Yes;
            var outer = rtl ? new Rectangle(Width - size - 2, cy, size, size) : new Rectangle(1, cy, size, size);

            Color fillBg = IsDayTheme ? Color.White : InputBackColor;
            Color border = (Checked || _hover) ? AccentColor : (IsDayTheme ? Color.FromArgb(100, 116, 139) : Color.FromArgb(148, 136, 188));
            using (var bgBrush = new SolidBrush(fillBg))
            {
                g.FillEllipse(bgBrush, outer);
            }
            using (var pen = new Pen(border, Checked ? 2f : 1.5f))
            {
                g.DrawEllipse(pen, outer);
            }
            if (Checked)
            {
                var dot = new Rectangle(outer.X + 4, outer.Y + 4, size - 8, size - 8);
                using var dotBrush = new SolidBrush(AccentColor);
                g.FillEllipse(dotBrush, dot);
            }

            var textRect = rtl
                ? new Rectangle(2, 0, Math.Max(10, Width - size - 12), Height)
                : new Rectangle(size + 10, 0, Math.Max(10, Width - size - 12), Height);
            var flags = TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | (rtl ? (TextFormatFlags.Right | TextFormatFlags.RightToLeft) : TextFormatFlags.Left);
            TextRenderer.DrawText(g, Text, Font, textRect, ForeColor, flags);
        }
    }

    public sealed class StormTextBox : Control
    {
        private readonly TextBox _inner;
        private Color _inputBackColor = Color.FromArgb(22, 18, 42);
        private bool _hover = false;
        private bool _focused = false;

        public Color InputBackColor
        {
            get => _inputBackColor;
            set
            {
                _inputBackColor = value;
                if (_inner != null) _inner.BackColor = value;
                Invalidate();
            }
        }
        public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
        public bool IsDayTheme { get; set; } = false;

        [System.Diagnostics.CodeAnalysis.AllowNull]
        public override string Text
        {
            get => _inner?.Text ?? "";
            set
            {
                if (_inner != null && _inner.Text != (value ?? ""))
                    _inner.Text = value ?? "";
            }
        }

        public StormTextBox()
        {
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
            Height = 32;
            Cursor = Cursors.IBeam;
            _inner = new TextBox
            {
                BorderStyle = BorderStyle.None,
                Multiline = false,
                BackColor = _inputBackColor,
                ForeColor = Color.White,
                RightToLeft = RightToLeft.No
            };
            _inner.GotFocus += (s, e) => { _focused = true; Invalidate(); };
            _inner.LostFocus += (s, e) => { _focused = false; Invalidate(); };
            _inner.MouseEnter += (s, e) => { _hover = true; Invalidate(); };
            _inner.MouseLeave += (s, e) => { _hover = false; Invalidate(); };
            _inner.TextChanged += (s, e) => OnTextChanged(e);
            Controls.Add(_inner);
            CenterInnerTextBox();
        }

        public void CenterInnerTextBox()
        {
            if (_inner == null) return;
            const int padX = 12;
            int boxTop = 2;
            int boxH = Math.Max(16, Height - 5);
            _inner.Width = Math.Max(20, Width - padX * 2);
            int y = boxTop + Math.Max(1, (boxH - _inner.PreferredHeight) / 2);
            _inner.Location = new Point(padX, y);
        }

        protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnMouseDown(MouseEventArgs e) { _inner?.Focus(); base.OnMouseDown(e); }
        protected override void OnResize(EventArgs e) { base.OnResize(e); CenterInnerTextBox(); }
        protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); CenterInnerTextBox(); }
        protected override void OnFontChanged(EventArgs e)
        {
            base.OnFontChanged(e);
            if (_inner != null)
            {
                _inner.Font = Font;
                CenterInnerTextBox();
            }
        }
        protected override void OnForeColorChanged(EventArgs e)
        {
            base.OnForeColorChanged(e);
            if (_inner != null) _inner.ForeColor = ForeColor;
        }
        protected override void OnRightToLeftChanged(EventArgs e)
        {
            base.OnRightToLeftChanged(e);
            // Keep file paths strictly LTR so drive letters never reorder
            if (_inner != null) _inner.RightToLeft = RightToLeft.No;
        }

        protected override void OnPaint(PaintEventArgs pevent)
        {
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(13, 11, 24)));

            Rectangle rect = new Rectangle(1, 2, Width - 3, Height - 5);
            using var path = InstallerForm.GetRoundedRectPath(rect, 9);

            Rectangle shadowRect = new Rectangle(1, 4, Width - 3, Height - 5);
            using (var shadowPath = InstallerForm.GetRoundedRectPath(shadowRect, 9))
            using (var shadowBrush = new SolidBrush(IsDayTheme ? Color.FromArgb(22, 15, 23, 42) : Color.FromArgb(120, 0, 0, 0)))
            {
                g.FillPath(shadowBrush, shadowPath);
            }

            using (var fill = new SolidBrush(_inputBackColor))
            {
                g.FillPath(fill, path);
            }

            using (var innerShade = new Pen(IsDayTheme ? Color.FromArgb(22, 15, 23, 42) : Color.FromArgb(80, 0, 0, 0), 1f))
            {
                g.DrawLine(innerShade, rect.X + 10, rect.Y + 1, rect.Right - 10, rect.Y + 1);
            }

            if (_focused)
            {
                using var glowPen = new Pen(Color.FromArgb(56, AccentColor), 2.0f);
                g.DrawPath(glowPen, path);
                using var borderPen = new Pen(AccentColor, 1.0f);
                g.DrawPath(borderPen, path);
            }
            else if (_hover)
            {
                using var borderPen = new Pen(Color.FromArgb(185, AccentColor), 1.0f);
                g.DrawPath(borderPen, path);
            }
            else
            {
                Color borderCol = IsDayTheme ? Color.FromArgb(148, 163, 184) : Color.FromArgb(77, 218, 206, 255);
                using var borderPen = new Pen(borderCol, 1.0f);
                g.DrawPath(borderPen, path);
            }
        }
    }

    public sealed class StormProgressBar : Control
    {
        private int _targetValue = 0;
        private float _displayValue = 0f;
        private int _lastEmittedPercent = -1;
        private float _phase = 0f;
        private bool _isCompleted = false;
        private Color _accentColor = Color.FromArgb(139, 92, 246);
        private Color _trackBackColor = Color.FromArgb(24, 20, 44);
        private bool _isDayTheme = false;
        private readonly System.Windows.Forms.Timer _animTimer;

        public event Action<int>? DisplayPercentChanged;

        public StormProgressBar()
        {
            SetStyle(
                ControlStyles.AllPaintingInWmPaint
                | ControlStyles.OptimizedDoubleBuffer
                | ControlStyles.ResizeRedraw
                | ControlStyles.UserPaint,
                true);
            Size = new Size(788, 16);
            TabStop = false;
            _animTimer = new System.Windows.Forms.Timer { Interval = 16 };
            _animTimer.Tick += (_, _) => OnAnimTick();
        }

        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public int Value
        {
            get => _targetValue;
            set
            {
                int clamped = Math.Clamp(value, 0, 100);
                _targetValue = clamped;
                EnsureTimerState();
                Invalidate();
            }
        }

        public float DisplayValue => _displayValue;

        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public bool IsCompleted
        {
            get => _isCompleted;
            set
            {
                if (_isCompleted != value)
                {
                    _isCompleted = value;
                    Invalidate();
                }
            }
        }

        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public Color AccentColor
        {
            get => _accentColor;
            set { _accentColor = value; Invalidate(); }
        }

        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public Color TrackBackColor
        {
            get => _trackBackColor;
            set { _trackBackColor = value; Invalidate(); }
        }

        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public bool IsDayTheme
        {
            get => _isDayTheme;
            set { _isDayTheme = value; Invalidate(); }
        }

        public void ResetInstant(int val = 0)
        {
            int clamped = Math.Clamp(val, 0, 100);
            _targetValue = clamped;
            _displayValue = clamped;
            _isCompleted = false;
            _phase = 0f;
            EmitPercentIfChanged(clamped);
            EnsureTimerState();
            Invalidate();
        }

        public async Task WaitForSmoothReachAsync(int target, int maxMs = 360)
        {
            int clamped = Math.Clamp(target, 0, 100);
            Value = clamped;
            var sw = Stopwatch.StartNew();
            while (!IsDisposed && sw.ElapsedMilliseconds < maxMs && Math.Abs(_displayValue - clamped) > 0.5f)
            {
                StepEasing();
                Invalidate();
                await Task.Delay(16);
            }
            if (!IsDisposed)
            {
                _displayValue = clamped;
                _targetValue = clamped;
                EmitPercentIfChanged(clamped);
                Invalidate();
            }
        }

        internal void AdvanceAnimationForTest(float phaseDelta, float? forceDisplayValue = null)
        {
            _phase += phaseDelta;
            if (forceDisplayValue.HasValue)
            {
                float clamped = Math.Clamp(forceDisplayValue.Value, 0f, 100f);
                _displayValue = clamped;
                _targetValue = (int)Math.Round(clamped);
                EmitPercentIfChanged(_targetValue);
            }
            Invalidate();
        }

        protected override void OnVisibleChanged(EventArgs e)
        {
            base.OnVisibleChanged(e);
            EnsureTimerState();
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            EnsureTimerState();
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                _animTimer.Stop();
                _animTimer.Dispose();
            }
            base.Dispose(disposing);
        }

        private void EnsureTimerState()
        {
            bool shouldRun = Visible && IsHandleCreated && !IsDisposed && !DesignMode;
            if (shouldRun && !_animTimer.Enabled) _animTimer.Start();
            else if (!shouldRun && _animTimer.Enabled) _animTimer.Stop();
        }

        private void EmitPercentIfChanged(int pct)
        {
            if (pct != _lastEmittedPercent)
            {
                _lastEmittedPercent = pct;
                DisplayPercentChanged?.Invoke(pct);
            }
        }

        private void StepEasing()
        {
            _phase += _isCompleted ? 0.055f : 0.095f;
            if (_phase > 6283f) _phase -= 6283f;
            float diff = _targetValue - _displayValue;
            if (Math.Abs(diff) < 0.25f)
            {
                _displayValue = _targetValue;
            }
            else
            {
                _displayValue += Math.Sign(diff) * Math.Max(0.7f, Math.Abs(diff) * 0.22f);
            }
            EmitPercentIfChanged(Math.Clamp((int)Math.Round(_displayValue), 0, 100));
        }

        private void OnAnimTick()
        {
            if (IsDisposed || !Visible) { _animTimer.Stop(); return; }
            StepEasing();
            Invalidate();
        }

        private static GraphicsPath CreatePillPath(RectangleF r)
        {
            var path = new GraphicsPath();
            float d = Math.Max(2f, Math.Min(r.Height, r.Width));
            path.AddArc(r.X, r.Y, d, d, 90, 180);
            path.AddArc(r.Right - d, r.Y, d, d, 270, 180);
            path.CloseFigure();
            return path;
        }

        private static Color BlendColor(Color a, Color b, float t)
        {
            t = Math.Clamp(t, 0f, 1f);
            return Color.FromArgb(
                (int)Math.Round(a.A + (b.A - a.A) * t),
                (int)Math.Round(a.R + (b.R - a.R) * t),
                (int)Math.Round(a.G + (b.G - a.G) * t),
                (int)Math.Round(a.B + (b.B - a.B) * t));
        }

        private static Color ScaleColor(Color c, float factor, int alpha = 255)
        {
            return Color.FromArgb(
                Math.Clamp(alpha, 0, 255),
                Math.Clamp((int)Math.Round(c.R * factor), 0, 255),
                Math.Clamp((int)Math.Round(c.G * factor), 0, 255),
                Math.Clamp((int)Math.Round(c.B * factor), 0, 255));
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;

            Color parentBg = InstallerForm.ResolveOpaqueBackColor(Parent, BackColor);
            g.Clear(parentBg);

            if (Width < 8 || Height < 6) return;

            RectangleF trackRect = new RectangleF(0.5f, 1.0f, Width - 1.5f, Height - 2.5f);
            using var pillPath = CreatePillPath(trackRect);

            // Subtle outer ambient shadow under the capsule
            RectangleF shadowRect = new RectangleF(trackRect.X + 0.5f, trackRect.Y + 1.0f, trackRect.Width - 1f, trackRect.Height);
            using (var shadowPath = CreatePillPath(shadowRect))
            using (var shadowBrush = new SolidBrush(_isDayTheme ? Color.FromArgb(20, 15, 23, 42) : Color.FromArgb(95, 0, 0, 0)))
            {
                g.FillPath(shadowBrush, shadowPath);
            }

            // Recessed volumetric track
            Color trackTop = _isDayTheme ? Color.FromArgb(212, 221, 234) : ScaleColor(_trackBackColor, 0.72f);
            Color trackBot = _isDayTheme ? Color.FromArgb(232, 238, 246) : ScaleColor(_trackBackColor, 1.18f);
            using (var trackBrush = new LinearGradientBrush(trackRect, trackTop, trackBot, LinearGradientMode.Vertical))
            {
                g.FillPath(trackBrush, pillPath);
            }

            // Subtle diagonal storm-cloud ambient bands on track
            var savedTrackState = g.Save();
            g.SetClip(pillPath, CombineMode.Intersect);
            float stripeOffset = (_phase * 14f) % 44f;
            using (var trackCloudBrush = new SolidBrush(Color.FromArgb(_isDayTheme ? 18 : 22, _accentColor)))
            {
                for (float sx = -44f + stripeOffset; sx < trackRect.Right + 44f; sx += 44f)
                {
                    PointF[] band =
                    {
                        new PointF(sx, trackRect.Bottom + 1f),
                        new PointF(sx + 16f, trackRect.Bottom + 1f),
                        new PointF(sx + 28f, trackRect.Top - 1f),
                        new PointF(sx + 12f, trackRect.Top - 1f),
                    };
                    g.FillPolygon(trackCloudBrush, band);
                }
            }
            g.Restore(savedTrackState);

            float pct = Math.Clamp(_displayValue / 100f, 0f, 1f);
            float fillW = trackRect.Width * pct;
            bool isRtl = RightToLeft == RightToLeft.Yes;

            if (fillW >= 1.5f)
            {
                float fillX = isRtl ? (trackRect.Right - fillW) : trackRect.X;
                RectangleF fillRect = new RectangleF(fillX, trackRect.Y, fillW, trackRect.Height);

                var savedFillState = g.Save();
                g.SetClip(pillPath, CombineMode.Intersect);
                g.SetClip(fillRect, CombineMode.Intersect);

                // Layer 1: Aurora storm base gradient synced with active AccentColor
                Color stormCyan = _isCompleted ? Color.FromArgb(52, 211, 153) : Color.FromArgb(34, 211, 238);
                Color gradStart = ScaleColor(_accentColor, _isDayTheme ? 0.78f : 0.62f);
                Color gradMid = _isCompleted ? BlendColor(_accentColor, Color.FromArgb(16, 185, 129), 0.58f) : _accentColor;
                Color gradTip = BlendColor(stormCyan, Color.White, _isDayTheme ? 0.08f : 0.24f);
                Color gradHighlight = BlendColor(_accentColor, Color.White, 0.36f);

                float pulse = 0.5f + 0.5f * (float)Math.Sin(_phase * 0.9f);
                RectangleF gradRect = new RectangleF(
                    Math.Min(fillRect.X, trackRect.X),
                    trackRect.Y,
                    Math.Max(24f, fillRect.Width + 1f),
                    trackRect.Height);
                using (var baseBrush = new LinearGradientBrush(gradRect, gradStart, gradTip, isRtl ? 180f : 0f))
                {
                    var blend = new ColorBlend(4)
                    {
                        Positions = new[] { 0f, 0.38f + 0.14f * pulse, 0.76f, 1f },
                        Colors = new[] { gradStart, gradMid, BlendColor(gradMid, stormCyan, 0.65f), _isCompleted ? stormCyan : gradHighlight }
                    };
                    baseBrush.InterpolationColors = blend;
                    g.FillRectangle(baseBrush, fillRect);
                }

                // Layer 2: Two counter-drifting sinusoidal storm energy waves
                float midY = trackRect.Y + trackRect.Height * 0.52f;
                for (int w = 0; w < 2; w++)
                {
                    float speed = w == 0 ? 1.55f : -1.15f;
                    float freq = w == 0 ? 0.085f : 0.125f;
                    float amp = w == 0 ? 3.2f : 2.3f;
                    int waveAlpha = w == 0 ? 58 : 42;
                    Color waveCol = w == 0 ? Color.FromArgb(waveAlpha, 34, 211, 238) : Color.FromArgb(waveAlpha, 240, 249, 255);
                    if (_isCompleted && w == 0) waveCol = Color.FromArgb(54, 110, 231, 183);

                    int step = 8;
                    var pts = new List<PointF>();
                    for (float x = fillRect.X - step; x <= fillRect.Right + step; x += step)
                    {
                        float y = midY + (float)Math.Sin(x * freq + _phase * speed + w * 2.1f) * amp;
                        pts.Add(new PointF(x, y));
                    }
                    pts.Add(new PointF(fillRect.Right + step, trackRect.Bottom + 2f));
                    pts.Add(new PointF(fillRect.X - step, trackRect.Bottom + 2f));
                    using var waveBrush = new SolidBrush(waveCol);
                    g.FillPolygon(waveBrush, pts.ToArray());
                }

                // Layer 3: Procedural 2-pass electric lightning bolt inside the active storm fill
                if (fillW >= 22f)
                {
                    float boltIntensity = _isCompleted ? 0.55f : 1.0f;
                    int segStep = 12;
                    var boltPts = new List<PointF>();
                    int idx = 0;
                    for (float x = fillRect.X + 4f; x < fillRect.Right - 4f; x += segStep)
                    {
                        float h1 = (float)Math.Sin(idx * 2.7f + _phase * 2.4f);
                        float h2 = (float)Math.Cos(idx * 4.9f - _phase * 3.8f);
                        float h3 = (float)Math.Sin(idx * 7.3f + _phase * 1.9f);
                        float rawOffset = (h1 * 0.45f + h2 * 0.35f + h3 * 0.20f) * (trackRect.Height * 0.33f);
                        // Occasional sharper fork pulse along the bolt
                        float spike = (Math.Abs(Math.Sin(idx * 1.6f + _phase * 1.35f)) > 0.90) ? Math.Sign(h1 == 0 ? 1f : h1) * 2.2f : 0f;
                        float y = Math.Clamp(midY + rawOffset + spike, trackRect.Top + 2.2f, trackRect.Bottom - 2.2f);
                        boltPts.Add(new PointF(x, y));
                        idx++;
                    }
                    if (boltPts.Count >= 2)
                    {
                        var boltArr = boltPts.ToArray();
                        Color haloCol = _isCompleted
                            ? Color.FromArgb((int)(90 * boltIntensity), 110, 231, 183)
                            : Color.FromArgb((int)(120 * boltIntensity), 56, 189, 248);
                        Color coreCol = Color.FromArgb((int)(225 * boltIntensity), 240, 252, 255);
                        using var haloPen = new Pen(haloCol, 3.0f) { LineJoin = LineJoin.Round, StartCap = LineCap.Round, EndCap = LineCap.Round };
                        using var corePen = new Pen(coreCol, 1.15f) { LineJoin = LineJoin.Round, StartCap = LineCap.Round, EndCap = LineCap.Round };
                        g.DrawLines(haloPen, boltArr);
                        g.DrawLines(corePen, boltArr);
                    }
                }

                // Layer 4: Traveling angled comet shimmer sweep
                float sweepSpan = Math.Max(120f, fillW + 100f);
                float sweepPos = (_phase * 38f) % sweepSpan;
                float sweepX = isRtl ? (fillRect.Right + 50f - sweepPos) : (fillRect.X - 50f + sweepPos);
                RectangleF sweepRect = new RectangleF(sweepX - 42f, trackRect.Top, 84f, trackRect.Height);
                using (var sweepBrush = new LinearGradientBrush(sweepRect, Color.Transparent, Color.Transparent, LinearGradientMode.Horizontal))
                {
                    sweepBrush.InterpolationColors = new ColorBlend(3)
                    {
                        Positions = new[] { 0f, 0.5f, 1f },
                        Colors = new[]
                        {
                            Color.FromArgb(0, 255, 255, 255),
                            Color.FromArgb(_isCompleted ? 88 : 122, 255, 255, 255),
                            Color.FromArgb(0, 255, 255, 255)
                        }
                    };
                    PointF[] slant =
                    {
                        new PointF(sweepX - 36f, trackRect.Bottom + 1f),
                        new PointF(sweepX + 26f, trackRect.Bottom + 1f),
                        new PointF(sweepX + 42f, trackRect.Top - 1f),
                        new PointF(sweepX - 20f, trackRect.Top - 1f),
                    };
                    g.FillPolygon(sweepBrush, slant);
                }

                // Layer 5: Glowing leading plasma head + 2 micro-sparks while advancing
                if (pct > 0.01f && pct < 0.995f)
                {
                    float headX = isRtl ? fillRect.Left : fillRect.Right;
                    using (var auraBrush = new SolidBrush(Color.FromArgb(145, 56, 189, 248)))
                    {
                        g.FillEllipse(auraBrush, headX - 11f, trackRect.Top - 2f, 22f, trackRect.Height + 4f);
                    }
                    using (var coreBrush = new SolidBrush(Color.FromArgb(245, 240, 253, 255)))
                    {
                        g.FillEllipse(coreBrush, headX - 4.5f, midY - 4.5f, 9f, 9f);
                    }
                    float dir = isRtl ? 1f : -1f;
                    for (int s = 0; s < 2; s++)
                    {
                        float sx = headX + dir * (11f + s * 9f + (float)Math.Sin(_phase * 3.1f + s * 1.9f) * 3.5f);
                        float sy = midY + (float)Math.Cos(_phase * 4.2f + s * 2.4f) * 4.2f;
                        using var sparkBrush = new SolidBrush(Color.FromArgb(190 - s * 50, 224, 242, 254));
                        g.FillEllipse(sparkBrush, sx - 1.5f, sy - 1.5f, 3f, 3f);
                    }
                }

                // Layer 6: Top volumetric 3D glass specular rim
                RectangleF glossRect = new RectangleF(trackRect.X, trackRect.Y, trackRect.Width, Math.Max(2f, trackRect.Height * 0.48f));
                using (var glossBrush = new LinearGradientBrush(glossRect, Color.FromArgb(72, 255, 255, 255), Color.FromArgb(0, 255, 255, 255), LinearGradientMode.Vertical))
                {
                    g.FillRectangle(glossBrush, glossRect);
                }

                g.Restore(savedFillState);
            }

            // Crisp outer capsule border
            Color borderColor = _isCompleted
                ? Color.FromArgb(_isDayTheme ? 180 : 210, _isDayTheme ? Color.FromArgb(16, 185, 129) : Color.FromArgb(52, 211, 153))
                : (_isDayTheme ? BlendColor(Color.FromArgb(148, 163, 184), _accentColor, 0.35f) : Color.FromArgb(140, _accentColor));
            using (var borderPen = new Pen(borderColor, 1.15f))
            {
                g.DrawPath(borderPen, pillPath);
            }
        }
    }

    public sealed class StormComboBox : ComboBox
    {
        [StructLayout(LayoutKind.Sequential)]
        private struct RECT { public int Left, Top, Right, Bottom; }

        [StructLayout(LayoutKind.Sequential)]
        private struct POINT { public int X, Y; }

        [StructLayout(LayoutKind.Sequential)]
        private struct COMBOBOXINFO
        {
            public int cbSize;
            public RECT rcItem;
            public RECT rcButton;
            public int stateButton;
            public IntPtr hwndCombo;
            public IntPtr hwndEdit;
            public IntPtr hwndList;
        }

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool GetComboBoxInfo(IntPtr hwndCombo, ref COMBOBOXINFO pcbi);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool GetCursorPos(out POINT lpPoint);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool GetClientRect(IntPtr hWnd, out RECT lpRect);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool ScreenToClient(IntPtr hWnd, ref POINT lpPoint);

        [DllImport("user32.dll", CharSet = CharSet.Auto)]
        private static extern IntPtr SendMessage(IntPtr hWnd, int msg, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool InvalidateRect(IntPtr hWnd, IntPtr lpRect, [MarshalAs(UnmanagedType.Bool)] bool bErase);

        private const int LB_GETCURSEL = 0x0188;
        private const int LB_ITEMFROMPOINT = 0x01A9;

        public Color PopupBackColor { get; set; } = Color.FromArgb(28, 24, 48);
        public Color PopupTextColor { get; set; } = Color.White;
        public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
        public bool IsDayTheme { get; set; } = false;
        public Font? RenderFont { get; set; }
        public Func<int, Color?>? SwatchResolver { get; set; }
        public bool SwatchIsCircle { get; set; } = false;
        public Func<int, Font?>? ItemFontResolver { get; set; }

        public event Action<int>? HoverPreviewChanged;
        public event Action<int>? CommittedIndexChanged;
        public event Action<int>? PreviewReverted;

        private int _committedIndex = -1;
        private int _previewIndex = -1;
        private bool _isDroppedDown = false;
        private bool _committedDuringDropDown = false;
        private bool _suppressEvents = false;
        private bool _drawPreviewQueued = false;
        private int _dropGen = 0;
        private IntPtr _hwndList = IntPtr.Zero;
        private POINT _lastCursorPos;
        private int _lastListCurSel = -1;
        private readonly System.Windows.Forms.Timer _hoverTimer;

        public int CommittedIndex => _committedIndex;

        public StormComboBox()
        {
            DrawMode = DrawMode.OwnerDrawFixed;
            DropDownStyle = ComboBoxStyle.DropDownList;
            FlatStyle = FlatStyle.Flat;
            ItemHeight = 22;
            MaxDropDownItems = 16;
            IntegralHeight = true;
            _hoverTimer = new System.Windows.Forms.Timer { Interval = 25 };
            _hoverTimer.Tick += HoverTimer_Tick;
        }

        public void SetCommittedIndex(int index)
        {
            _suppressEvents = true;
            try
            {
                _committedIndex = index;
                _previewIndex = index;
                if (index >= 0 && index < Items.Count)
                    SelectedIndex = index;
                else
                    SelectedIndex = -1;
            }
            finally
            {
                _suppressEvents = false;
            }
            Invalidate();
        }

        public void RepaintOpenList()
        {
            if (_hwndList != IntPtr.Zero)
                InvalidateRect(_hwndList, IntPtr.Zero, false);
            Invalidate();
        }

        private void AcquireListHandle()
        {
            _hwndList = IntPtr.Zero;
            if (!IsHandleCreated) return;
            var info = new COMBOBOXINFO { cbSize = Marshal.SizeOf<COMBOBOXINFO>() };
            if (GetComboBoxInfo(Handle, ref info))
                _hwndList = info.hwndList;
        }

        private bool IsCursorInsideListClient(out POINT clientPt)
        {
            clientPt = default;
            if (_hwndList == IntPtr.Zero) return false;
            if (!GetCursorPos(out POINT screenPt)) return false;
            if (!GetWindowRect(_hwndList, out RECT wrc)) return false;
            if (screenPt.X < wrc.Left || screenPt.X >= wrc.Right || screenPt.Y < wrc.Top || screenPt.Y >= wrc.Bottom)
                return false;
            clientPt = screenPt;
            if (!ScreenToClient(_hwndList, ref clientPt)) return false;
            if (!GetClientRect(_hwndList, out RECT crc)) return false;
            return clientPt.X >= 0 && clientPt.X < crc.Right && clientPt.Y >= 0 && clientPt.Y < crc.Bottom;
        }

        protected override void OnDropDown(EventArgs e)
        {
            if (_previewIndex != _committedIndex && _committedIndex >= 0)
                _previewIndex = _committedIndex;
            _dropGen++;
            _isDroppedDown = true;
            _committedDuringDropDown = false;
            _committedIndex = SelectedIndex;
            _previewIndex = _committedIndex;
            AcquireListHandle();
            GetCursorPos(out _lastCursorPos);
            _lastListCurSel = _hwndList != IntPtr.Zero ? SendMessage(_hwndList, LB_GETCURSEL, IntPtr.Zero, IntPtr.Zero).ToInt32() : -1;
            _hoverTimer.Start();
            base.OnDropDown(e);
        }

        private void HoverTimer_Tick(object? sender, EventArgs e)
        {
            if (!_isDroppedDown || !DroppedDown || IsDisposed)
            {
                _hoverTimer.Stop();
                return;
            }
            if (_hwndList == IntPtr.Zero) AcquireListHandle();
            if (_hwndList == IntPtr.Zero) return;

            GetCursorPos(out POINT pt);
            bool mouseMoved = pt.X != _lastCursorPos.X || pt.Y != _lastCursorPos.Y;
            int listCurSel = SendMessage(_hwndList, LB_GETCURSEL, IntPtr.Zero, IntPtr.Zero).ToInt32();
            int targetIdx = _previewIndex;

            if (IsCursorInsideListClient(out POINT clientPt))
            {
                int lparam = (clientPt.Y << 16) | (clientPt.X & 0xFFFF);
                int res = SendMessage(_hwndList, LB_ITEMFROMPOINT, IntPtr.Zero, new IntPtr(lparam)).ToInt32();
                int idx = res & 0xFFFF;
                int outside = (res >> 16) & 0xFFFF;
                if (outside == 0 && idx >= 0 && idx < Items.Count)
                {
                    if (mouseMoved || listCurSel == _lastListCurSel)
                        targetIdx = idx;
                    else if (listCurSel >= 0 && listCurSel < Items.Count)
                        targetIdx = listCurSel;
                }
            }
            else
            {
                if (listCurSel != _lastListCurSel && listCurSel >= 0 && listCurSel < Items.Count)
                    targetIdx = listCurSel;
                else if (mouseMoved && _committedIndex >= 0)
                    targetIdx = _committedIndex;
            }

            _lastCursorPos = pt;
            _lastListCurSel = listCurSel;

            if (targetIdx != _previewIndex && targetIdx >= 0 && targetIdx < Items.Count)
            {
                _previewIndex = targetIdx;
                HoverPreviewChanged?.Invoke(targetIdx);
                RepaintOpenList();
            }
        }

        protected override void OnSelectionChangeCommitted(EventArgs e)
        {
            _committedDuringDropDown = true;
            _committedIndex = SelectedIndex;
            _previewIndex = SelectedIndex;
            CommittedIndexChanged?.Invoke(SelectedIndex);
            base.OnSelectionChangeCommitted(e);
        }

        protected override void OnSelectedIndexChanged(EventArgs e)
        {
            if (_suppressEvents) return;
            if (_isDroppedDown)
            {
                if (SelectedIndex >= 0 && SelectedIndex != _previewIndex && SelectedIndex < Items.Count)
                {
                    _previewIndex = SelectedIndex;
                    HoverPreviewChanged?.Invoke(SelectedIndex);
                    RepaintOpenList();
                }
            }
            else
            {
                _committedIndex = SelectedIndex;
                _previewIndex = SelectedIndex;
                CommittedIndexChanged?.Invoke(SelectedIndex);
            }
            base.OnSelectedIndexChanged(e);
        }

        protected override void OnDropDownClosed(EventArgs e)
        {
            _hoverTimer.Stop();
            int gen = _dropGen;
            _isDroppedDown = false;
            _hwndList = IntPtr.Zero;
            if (_committedDuringDropDown)
            {
                _committedDuringDropDown = false;
                _committedIndex = SelectedIndex;
                _previewIndex = _committedIndex;
                CommittedIndexChanged?.Invoke(_committedIndex);
            }
            else if (IsHandleCreated && !IsDisposed)
            {
                // Defer to allow Win32 CBN_SELENDOK arriving immediately after CBN_CLOSEUP
                BeginInvoke(new Action(() => FinalizeDropDownClose(gen)));
            }
            else
            {
                FinalizeDropDownClose(gen);
            }
            base.OnDropDownClosed(e);
        }

        private void FinalizeDropDownClose(int gen)
        {
            if (IsDisposed || gen != _dropGen) return;
            if (_committedDuringDropDown)
            {
                _committedDuringDropDown = false;
                return;
            }
            if (SelectedIndex != _committedIndex && _committedIndex >= 0 && _committedIndex < Items.Count)
            {
                _suppressEvents = true;
                try { SelectedIndex = _committedIndex; }
                finally { _suppressEvents = false; }
            }
            bool needsRevert = _previewIndex != _committedIndex;
            _previewIndex = _committedIndex;
            if (needsRevert)
                PreviewReverted?.Invoke(_committedIndex);
            Invalidate();
        }

        internal void SimulateOpenDropDown()
        {
            _dropGen++;
            _isDroppedDown = true;
            _committedDuringDropDown = false;
            _committedIndex = SelectedIndex;
            _previewIndex = _committedIndex;
        }

        internal void SimulateHoverPreview(int index)
        {
            if (!_isDroppedDown || index < 0 || index >= Items.Count) return;
            if (index != _previewIndex)
            {
                _previewIndex = index;
                HoverPreviewChanged?.Invoke(index);
                RepaintOpenList();
            }
        }

        internal void SimulateCommitSelection(int index)
        {
            if (index < 0 || index >= Items.Count) return;
            _suppressEvents = true;
            try { SelectedIndex = index; }
            finally { _suppressEvents = false; }
            _committedDuringDropDown = true;
            _committedIndex = index;
            _previewIndex = index;
            _isDroppedDown = false;
            _dropGen++;
            CommittedIndexChanged?.Invoke(index);
            Invalidate();
        }

        internal void SimulateCancelDropDown()
        {
            int gen = _dropGen;
            _isDroppedDown = false;
            _committedDuringDropDown = false;
            FinalizeDropDownClose(gen);
        }

        protected override void OnDrawItem(DrawItemEventArgs e)
        {
            bool isEdit = e.State.HasFlag(DrawItemState.ComboBoxEdit);
            bool isSelected = e.State.HasFlag(DrawItemState.Selected);

            if (!isEdit && _isDroppedDown && isSelected && e.Index >= 0 && e.Index != _previewIndex && !_drawPreviewQueued && IsCursorInsideListClient(out _))
            {
                int idx = e.Index;
                _drawPreviewQueued = true;
                BeginInvoke(new Action(() =>
                {
                    _drawPreviewQueued = false;
                    if (_isDroppedDown && !IsDisposed && idx != _previewIndex && idx >= 0 && idx < Items.Count)
                    {
                        _previewIndex = idx;
                        HoverPreviewChanged?.Invoke(idx);
                    }
                }));
            }

            Color bg = PopupBackColor;
            if (!isEdit && isSelected)
            {
                int a = IsDayTheme ? 48 : 84;
                bg = Color.FromArgb(
                    (PopupBackColor.R * (255 - a) + AccentColor.R * a) / 255,
                    (PopupBackColor.G * (255 - a) + AccentColor.G * a) / 255,
                    (PopupBackColor.B * (255 - a) + AccentColor.B * a) / 255);
            }
            using (var bgBrush = new SolidBrush(bg))
            {
                e.Graphics.FillRectangle(bgBrush, e.Bounds);
            }

            if (!isEdit && isSelected)
            {
                using var barBrush = new SolidBrush(AccentColor);
                e.Graphics.FillRectangle(barBrush, e.Bounds.X, e.Bounds.Y, 3, e.Bounds.Height);
            }

            if (e.Index < 0 || e.Index >= Items.Count) return;

            int textX = e.Bounds.X + (isEdit ? 4 : 7);
            Color? swatch = SwatchResolver?.Invoke(e.Index);
            if (swatch.HasValue)
            {
                var swRect = new Rectangle(textX, e.Bounds.Y + (e.Bounds.Height - 10) / 2, 10, 10);
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                using var swBrush = new SolidBrush(swatch.Value);
                using var swPen = new Pen(IsDayTheme ? Color.FromArgb(120, 15, 23, 42) : Color.FromArgb(140, 255, 255, 255), 1f);
                if (SwatchIsCircle)
                {
                    e.Graphics.FillEllipse(swBrush, swRect);
                    e.Graphics.DrawEllipse(swPen, swRect);
                }
                else
                {
                    e.Graphics.FillRectangle(swBrush, swRect);
                    e.Graphics.DrawRectangle(swPen, swRect);
                }
                textX += 16;
            }

            string text = Items[e.Index]?.ToString() ?? "";
            Font drawFont = (!isEdit ? ItemFontResolver?.Invoke(e.Index) : null) ?? RenderFont ?? Font;
            var textRect = new Rectangle(textX, e.Bounds.Y, Math.Max(8, e.Bounds.Right - textX - 4), e.Bounds.Height);
            TextRenderer.DrawText(e.Graphics, text, drawFont, textRect, PopupTextColor,
                TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                _hoverTimer.Stop();
                _hoverTimer.Dispose();
            }
            base.Dispose(disposing);
        }
    }

    internal static class EmbeddedFonts
    {
        [DllImport("gdi32.dll")]
        private static extern IntPtr AddFontMemResourceEx(IntPtr pbFont, uint cbFont, IntPtr pdv, [In] ref uint pcFonts);

        private static readonly List<System.Drawing.Text.PrivateFontCollection> _collections = new();
        private static readonly List<IntPtr> _pinnedBuffers = new();
        private static readonly List<IntPtr> _gdiHandles = new();
        private static readonly Dictionary<string, FontFamily> _families = new(StringComparer.OrdinalIgnoreCase);
        private static bool _loaded = false;

        private static string ExtractFamilyKey(string resName)
        {
            string file = resName;
            int idx = file.LastIndexOf('.');
            if (idx > 0)
            {
                string withoutExt = file.Substring(0, idx);
                int dot = withoutExt.LastIndexOf('.');
                if (dot >= 0) file = withoutExt.Substring(dot + 1);
                else file = withoutExt;
            }
            int us = file.IndexOf('_');
            return us > 0 ? file.Substring(0, us) : file;
        }

        public static void EnsureLoaded()
        {
            if (_loaded) return;
            _loaded = true;
            try
            {
                var asm = Assembly.GetExecutingAssembly();
                var byFamily = new Dictionary<string, System.Drawing.Text.PrivateFontCollection>(StringComparer.OrdinalIgnoreCase);
                foreach (var resName in asm.GetManifestResourceNames())
                {
                    if (!resName.EndsWith(".ttf", StringComparison.OrdinalIgnoreCase)) continue;
                    using var stream = asm.GetManifestResourceStream(resName);
                    if (stream == null) continue;
                    using var ms = new MemoryStream();
                    stream.CopyTo(ms);
                    byte[] data = ms.ToArray();
                    if (data.Length < 100) continue;

                    IntPtr ptr = Marshal.AllocCoTaskMem(data.Length);
                    Marshal.Copy(data, 0, ptr, data.Length);
                    _pinnedBuffers.Add(ptr);

                    string key = ExtractFamilyKey(resName);
                    if (!byFamily.TryGetValue(key, out var pfc))
                    {
                        pfc = new System.Drawing.Text.PrivateFontCollection();
                        byFamily[key] = pfc;
                        _collections.Add(pfc);
                    }
                    pfc.AddMemoryFont(ptr, data.Length);

                    uint cFonts = 1;
                    IntPtr hGdi = AddFontMemResourceEx(ptr, (uint)data.Length, IntPtr.Zero, ref cFonts);
                    if (hGdi != IntPtr.Zero) _gdiHandles.Add(hGdi);
                }
                foreach (var pfc in _collections)
                {
                    foreach (var ff in pfc.Families)
                    {
                        _families[ff.Name] = ff;
                    }
                }
            }
            catch { }
        }

        public static FontFamily? TryGet(string name)
        {
            EnsureLoaded();
            return _families.TryGetValue(name, out var ff) ? ff : null;
        }
    }

    internal sealed record LangPack(
        string Code,
        string Endonym,
        bool Rtl,
        string Subtitle,
        string ModeTitle,
        string ModeStandard,
        string ModePortable,
        string PathTitle,
        string Browse,
        string DropHint,
        string OptionsTitle,
        string OptDesktop,
        string OptStartMenu,
        string OptFirewall,
        string OptCert,
        string OptRunAfter,
        string OptLongPaths,
        string OptAssocPkg,
        string Cancel,
        string CloseBtn,
        string Install,
        string DoneBtn,
        string StepStop,
        string StepCert,
        string StepExtract,
        string StepIntegrate,
        string StepFirewall,
        string StepDone,
        string ErrPrefix,
        string UninstDone,
        string UninstTitle);

    public sealed class InstallerForm : Form
    {
        private const string AppDisplayName = "STORM PS4 PKG SENDER";
        private const string AppVersion = "2.4.0";
        private const string AppFolderName = "STORM PS4 PKG SENDER";
        private const string ExeName = "STORM PS4 PKG SENDER.exe";
        private const string UninstallExeName = "Uninstall.exe";
        private const string UninstallSubKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM PS4 PKG SENDER";

        private static readonly LangPack[] Languages = BuildLanguages();

        private Panel headerPanel = null!;
        private Panel bodyPanel = null!;
        private Panel bottomPanel = null!;
        private Label lblTitle = null!;
        private Label lblSubtitle = null!;
        private Label lblModeTitle = null!;
        private StormRadioButton rbStandard = null!;
        private StormRadioButton rbPortable = null!;
        private Label lblPathTitle = null!;
        private StormTextBox txtInstallPath = null!;
        private VolumetricButton btnBrowse = null!;
        private Label lblDropHint = null!;
        private Label lblOptionsTitle = null!;

        private StormCheckBox chkDesktop = null!;
        private StormCheckBox chkStartMenu = null!;
        private StormCheckBox chkFirewall = null!;
        private StormCheckBox chkInstallCert = null!;
        private StormCheckBox chkRunAfter = null!;
        private StormCheckBox chkLongPaths = null!;
        private StormCheckBox chkAssocPkg = null!;

        private StormComboBox cmbLang = null!;
        private StormComboBox cmbTheme = null!;
        private StormComboBox cmbAccent = null!;
        private StormComboBox cmbFont = null!;
        private readonly List<Font> _contentFonts = new();
        private readonly List<Font> _chromeFonts = new();
        private readonly Dictionary<int, Font> _dropdownFontCache = new();
        private int _committedLangIndex = 1;
        private string _committedTheme = "MIDNIGHT";
        private int _committedAccentIndex = 0;
        private string _committedFont = "Century Gothic";

        private StormProgressBar progressBar = null!;
        private Label lblStatus = null!;
        private Label lblPercent = null!;
        private VolumetricButton btnCancel = null!;
        private VolumetricButton btnInstall = null!;

        private Bitmap? _headerLogoBitmap;
        private Bitmap? _stormBrandBitmap;
        private bool isInstalling = false;
        private bool isCompleted = false;
        private bool isDayTheme = false;
        private Color currentAccent = Color.FromArgb(139, 92, 246);
        private LangPack currentPack = Languages[1]; // en fallback
        private string? detectedInstallLocation;

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern int SetCurrentProcessExplicitAppUserModelID(string appID);

        [DllImport("dwmapi.dll", PreserveSig = true)]
        private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

        [DllImport("shell32.dll")]
        private static extern void DragAcceptFiles(IntPtr hwnd, bool fAccept);

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        private static extern uint DragQueryFile(IntPtr hDrop, uint iFile, System.Text.StringBuilder? lpszFile, int cch);

        [DllImport("shell32.dll")]
        private static extern void DragFinish(IntPtr hDrop);

        [DllImport("user32.dll", SetLastError = true)]
        private static extern bool ChangeWindowMessageFilterEx(IntPtr hWnd, uint message, uint action, IntPtr pChangeFilterStruct);

        [DllImport("user32.dll", SetLastError = true)]
        private static extern bool ChangeWindowMessageFilter(uint message, uint action);

        [DllImport("shell32.dll")]
        private static extern void SHChangeNotify(int wEventId, int uFlags, IntPtr dwItem1, IntPtr dwItem2);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool DeleteFileW(string name);

        private const uint MSGFLT_ALLOW = 1;
        private const uint WM_DROPFILES = 0x0233;
        private const uint WM_COPYDATA = 0x004A;
        private const uint WM_COPYGLOBALDATA = 0x0049;
        private const int SHCNE_ASSOCCHANGED = 0x08000000;
        private const int SHCNF_IDLIST = 0x0000;

        private static LangPack[] BuildLanguages() => new[]
        {
            // Strictly invariant alphabetical order by native endonym (Law #42)
            new LangPack("de", "Deutsch", false,
                $"Installationsassistent - {AppVersion}",
                "Installationsmodus:",
                $"Standardinstallation in C:\\Program Files\\{AppFolderName}",
                "Portabler Modus (.portable und data/-Ordner, ohne Registry)",
                "Zielordner (Drag-and-Drop aus dem Explorer):",
                "Durchsuchen...",
                "Ziehen Sie einen beliebigen Ordner aus dem Windows-Explorer direkt in dieses Fenster",
                "Integrationsoptionen:",
                $"Desktop-Verknüpfung erstellen ({AppDisplayName}.lnk)",
                "Im Startmenü registrieren",
                "Windows-Firewall-Ausnahmen hinzufügen (TCP/UDP)",
                "Zertifikat STORM SERTIFICATE (SIGNATURE) registrieren",
                $"{AppDisplayName} nach der Installation starten",
                "Lange Dateipfade aktivieren (Windows LongPathsEnabled)",
                ".pkg-Dateien mit STORM PS4 PKG SENDER verknüpfen",
                "Abbrechen", "Schließen", "Installieren", "Fertig",
                "Laufende Prozesse werden beendet...",
                "Zertifikat STORM SERTIFICATE (SIGNATURE) wird registriert...",
                $"Dateien von {AppDisplayName} werden entpackt...",
                "Verknüpfungen und Windows-Registrierung werden erstellt...",
                "Windows-Firewall-Regeln werden eingerichtet...",
                $"{AppDisplayName} wurde erfolgreich installiert!",
                "Fehler: ",
                $"{AppDisplayName} wurde erfolgreich deinstalliert.",
                $"{AppDisplayName} - Deinstallation"),

            new LangPack("en", "English", false,
                $"Setup Wizard - {AppVersion}",
                "Installation Mode:",
                $"Standard Installation to C:\\Program Files\\{AppFolderName}",
                "Portable Mode (Creates .portable and data/ folder, zero registry writes)",
                "Destination Folder (Drag-and-Drop from Explorer supported):",
                "Browse...",
                "Drag and drop any folder from Windows Explorer directly into this window",
                "System Integration Options:",
                $"Create Desktop Shortcut ({AppDisplayName}.lnk)",
                "Add to Windows Start Menu and Apps List",
                "Add Windows Firewall Inbound and Outbound Exceptions",
                "Register Unified Certificate STORM SERTIFICATE (SIGNATURE)",
                $"Launch {AppDisplayName} after installation",
                "Enable long file paths (Windows LongPathsEnabled)",
                "Associate .pkg files with STORM PS4 PKG SENDER",
                "Cancel", "Close", "Install", "Done",
                "Stopping running processes...",
                "Registering STORM SERTIFICATE (SIGNATURE)...",
                $"Extracting {AppDisplayName} files...",
                "Creating shortcuts and Windows registration...",
                "Configuring Windows Firewall rules...",
                $"{AppDisplayName} installed successfully!",
                "Error: ",
                $"{AppDisplayName} has been uninstalled.",
                $"{AppDisplayName} - Uninstall"),

            new LangPack("es", "Español", false,
                $"Asistente de instalación - {AppVersion}",
                "Modo de instalación:",
                $"Instalación estándar en C:\\Program Files\\{AppFolderName}",
                "Modo portátil (carpeta data/ y .portable, sin registro)",
                "Carpeta de destino (soporta arrastrar y soltar):",
                "Examinar...",
                "Arrastre cualquier carpeta desde el Explorador de Windows a esta ventana",
                "Opciones de integración:",
                $"Crear acceso directo en el Escritorio ({AppDisplayName}.lnk)",
                "Añadir al menú Inicio de Windows",
                "Añadir excepciones al Firewall de Windows (TCP/UDP)",
                "Registrar certificado STORM SERTIFICATE (SIGNATURE)",
                $"Iniciar {AppDisplayName} al finalizar",
                "Habilitar rutas largas (Windows LongPathsEnabled)",
                "Asociar archivos .pkg con STORM PS4 PKG SENDER",
                "Cancelar", "Cerrar", "Instalar", "Listo",
                "Deteniendo procesos en ejecución...",
                "Registrando STORM SERTIFICATE (SIGNATURE)...",
                $"Extrayendo archivos de {AppDisplayName}...",
                "Creando accesos directos y registro en Windows...",
                "Configurando reglas del Firewall de Windows...",
                $"{AppDisplayName} se instaló correctamente.",
                "Error: ",
                $"{AppDisplayName} ha sido desinstalado.",
                $"{AppDisplayName} - Desinstalación"),

            new LangPack("fr", "Français", false,
                $"Assistant d'installation - {AppVersion}",
                "Mode d'installation :",
                $"Installation standard dans C:\\Program Files\\{AppFolderName}",
                "Mode portable (dossiers .portable et data/, sans registre)",
                "Dossier de destination (glisser-déposer pris en charge) :",
                "Parcourir...",
                "Glissez-déposez un dossier depuis l'Explorateur Windows dans cette fenêtre",
                "Options d'intégration :",
                $"Créer un raccourci sur le Bureau ({AppDisplayName}.lnk)",
                "Ajouter au menu Démarrer de Windows",
                "Ajouter les exceptions du Pare-feu Windows (TCP/UDP)",
                "Enregistrer le certificat STORM SERTIFICATE (SIGNATURE)",
                $"Lancer {AppDisplayName} après l'installation",
                "Activer les chemins longs (Windows LongPathsEnabled)",
                "Associer les fichiers .pkg à STORM PS4 PKG SENDER",
                "Annuler", "Fermer", "Installer", "Terminé",
                "Arrêt des processus en cours...",
                "Enregistrement de STORM SERTIFICATE (SIGNATURE)...",
                $"Extraction des fichiers de {AppDisplayName}...",
                "Création des raccourcis et inscription Windows...",
                "Configuration des règles du Pare-feu Windows...",
                $"{AppDisplayName} a été installé avec succès !",
                "Erreur : ",
                $"{AppDisplayName} a été désinstallé.",
                $"{AppDisplayName} - Désinstallation"),

            new LangPack("it", "Italiano", false,
                $"Procedura d'installazione - {AppVersion}",
                "Modalità d'installazione:",
                $"Installazione standard in C:\\Program Files\\{AppFolderName}",
                "Modalità portatile (.portable e cartella data/, senza registro)",
                "Cartella di destinazione (drag-and-drop supportato):",
                "Sfoglia...",
                "Trascina una cartella da Esplora file direttamente in questa finestra",
                "Opzioni di integrazione:",
                $"Crea collegamento sul Desktop ({AppDisplayName}.lnk)",
                "Aggiungi al menu Start di Windows",
                "Aggiungi eccezioni a Windows Firewall (TCP/UDP)",
                "Registra certificato STORM SERTIFICATE (SIGNATURE)",
                $"Avvia {AppDisplayName} dopo l'installazione",
                "Abilita percorsi lunghi (Windows LongPathsEnabled)",
                "Associa i file .pkg a STORM PS4 PKG SENDER",
                "Annulla", "Chiudi", "Installa", "Fatto",
                "Arresto dei processi in esecuzione...",
                "Registrazione di STORM SERTIFICATE (SIGNATURE)...",
                $"Estrazione dei file di {AppDisplayName}...",
                "Creazione dei collegamenti e registrazione in Windows...",
                "Configurazione delle regole di Windows Firewall...",
                $"{AppDisplayName} installato correttamente!",
                "Errore: ",
                $"{AppDisplayName} è stato disinstallato.",
                $"{AppDisplayName} - Disinstallazione"),

            new LangPack("pt-BR", "Português (Brasil)", false,
                $"Assistente de instalação - {AppVersion}",
                "Modo de instalação:",
                $"Instalação padrão em C:\\Program Files\\{AppFolderName}",
                "Modo portátil (.portable e pasta data/, sem registro)",
                "Pasta de destino (suporta arrastar e soltar):",
                "Procurar...",
                "Arraste qualquer pasta do Explorador do Windows para esta janela",
                "Opções de integração:",
                $"Criar atalho na Área de Trabalho ({AppDisplayName}.lnk)",
                "Adicionar ao menu Iniciar do Windows",
                "Adicionar exceções no Firewall do Windows (TCP/UDP)",
                "Registrar certificado STORM SERTIFICATE (SIGNATURE)",
                $"Iniciar {AppDisplayName} após a instalação",
                "Ativar caminhos longos (Windows LongPathsEnabled)",
                "Associar arquivos .pkg ao STORM PS4 PKG SENDER",
                "Cancelar", "Fechar", "Instalar", "Concluído",
                "Encerrando processos em execução...",
                "Registrando STORM SERTIFICATE (SIGNATURE)...",
                $"Extraindo arquivos de {AppDisplayName}...",
                "Criando atalhos e registro no Windows...",
                "Configurando regras do Firewall do Windows...",
                $"{AppDisplayName} instalado com sucesso!",
                "Erro: ",
                $"{AppDisplayName} foi desinstalado.",
                $"{AppDisplayName} - Desinstalação"),

            new LangPack("vi", "Tiếng Việt", false,
                $"Trình cài đặt - {AppVersion}",
                "Chế độ cài đặt:",
                $"Cài đặt chuẩn vào C:\\Program Files\\{AppFolderName}",
                "Chế độ di động (.portable và thư mục data/, không ghi registry)",
                "Thư mục đích (hỗ trợ kéo và thả):",
                "Duyệt...",
                "Kéo và thả bất kỳ thư mục nào từ Windows Explorer vào cửa sổ này",
                "Tùy chọn tích hợp:",
                $"Tạo lối tắt trên Màn hình nền ({AppDisplayName}.lnk)",
                "Thêm vào menu Start của Windows",
                "Thêm ngoại lệ Tường lửa Windows (TCP/UDP)",
                "Đăng ký chứng chỉ STORM SERTIFICATE (SIGNATURE)",
                $"Mở {AppDisplayName} sau khi cài đặt",
                "Bật đường dẫn dài (Windows LongPathsEnabled)",
                "Liên kết tệp .pkg với STORM PS4 PKG SENDER",
                "Hủy", "Đóng", "Cài đặt", "Hoàn tất",
                "Đang dừng các tiến trình đang chạy...",
                "Đang đăng ký STORM SERTIFICATE (SIGNATURE)...",
                $"Đang giải nén tệp {AppDisplayName}...",
                "Đang tạo lối tắt và đăng ký Windows...",
                "Đang cấu hình quy tắc Tường lửa Windows...",
                $"Đã cài đặt {AppDisplayName} thành công!",
                "Lỗi: ",
                $"Đã gỡ cài đặt {AppDisplayName}.",
                $"{AppDisplayName} - Gỡ cài đặt"),

            new LangPack("be", "Беларуская", false,
                $"Майстар усталёўкі - {AppVersion}",
                "Рэжым усталёўкі:",
                $"Стандартная ўсталёўка ў C:\\Program Files\\{AppFolderName}",
                "Партатыўны рэжым (папка data/ і .portable, без рэестра)",
                "Папка прызначэння (падтрымліваецца Drag-and-Drop):",
                "Агляд...",
                "Перацягніце любую папку з Правадніка Windows прама ў гэтае акно",
                "Параметры інтэграцыі:",
                $"Стварыць ярлык на Працоўным стале ({AppDisplayName}.lnk)",
                "Дадаць у меню Пуск Windows",
                "Дадаць выключэнні Брандмаўэра Windows (TCP/UDP)",
                "Зарэгістраваць сертыфікат STORM SERTIFICATE (SIGNATURE)",
                $"Запусціць {AppDisplayName} пасля ўсталёўкі",
                "Уключыць доўгія шляхі (Windows LongPathsEnabled)",
                "Асацыяваць файлы .pkg са STORM PS4 PKG SENDER",
                "Адмена", "Закрыць", "Усталяваць", "Гатова",
                "Спыненне запушчаных працэсаў...",
                "Рэгістрацыя сертыфіката STORM SERTIFICATE (SIGNATURE)...",
                $"Распакоўка файлаў {AppDisplayName}...",
                "Стварэнне ярлыкоў і рэгістрацыя ў Windows...",
                "Налада правілаў Брандмаўэра Windows...",
                $"{AppDisplayName} паспяхова ўсталяваны!",
                "Памылка: ",
                $"{AppDisplayName} выдалены.",
                $"{AppDisplayName} - Выдаленне"),

            new LangPack("ru", "Русский", false,
                $"Мастер установки - {AppVersion}",
                "Режим установки:",
                $"Стандартная установка в C:\\Program Files\\{AppFolderName}",
                "Портативный режим (папка data/ и .portable, без реестра)",
                "Папка назначения (поддерживается Drag-and-Drop из Проводника):",
                "Обзор...",
                "Перетащите любую папку из Проводника Windows прямо в это окно",
                "Параметры интеграции:",
                $"Создать ярлык на Рабочем столе ({AppDisplayName}.lnk)",
                "Добавить в меню Пуск и список приложений Windows",
                "Добавить в исключения Брандмауэра Windows (TCP/UDP)",
                "Зарегистрировать единый сертификат STORM SERTIFICATE (SIGNATURE)",
                $"Запустить {AppDisplayName} сразу после завершения установки",
                "Включить длинные пути (Windows LongPathsEnabled)",
                "Ассоциировать файлы .pkg со STORM PS4 PKG SENDER",
                "Отмена", "Закрыть", "Установить", "Готово",
                "Остановка запущенных процессов...",
                "Регистрация сертификата STORM SERTIFICATE (SIGNATURE)...",
                $"Распаковка файлов {AppDisplayName}...",
                "Создание ярлыков и регистрация в Windows...",
                "Настройка правил Брандмауэра Windows...",
                $"{AppDisplayName} успешно установлен!",
                "Ошибка: ",
                $"{AppDisplayName} успешно удален.",
                $"{AppDisplayName} - Удаление"),

            new LangPack("uk", "Українська", false,
                $"Майстер встановлення - {AppVersion}",
                "Режим встановлення:",
                $"Стандартне встановлення в C:\\Program Files\\{AppFolderName}",
                "Портативний режим (папка data/ і .portable, без реєстру)",
                "Папка призначення (підтримується Drag-and-Drop):",
                "Огляд...",
                "Перетягніть будь-яку папку з Провідника Windows прямо в це вікно",
                "Параметри інтеграції:",
                $"Створити ярлик на Робочому столі ({AppDisplayName}.lnk)",
                "Додати в меню Пуск Windows",
                "Додати виключення Брандмауера Windows (TCP/UDP)",
                "Зареєструвати сертифікат STORM SERTIFICATE (SIGNATURE)",
                $"Запустити {AppDisplayName} після встановлення",
                "Увімкнути довгі шляхи (Windows LongPathsEnabled)",
                "Асоціювати файли .pkg зі STORM PS4 PKG SENDER",
                "Скасувати", "Закрити", "Встановити", "Готово",
                "Зупинка запущених процесів...",
                "Реєстрація сертифіката STORM SERTIFICATE (SIGNATURE)...",
                $"Розпакування файлів {AppDisplayName}...",
                "Створення ярликів та реєстрація в Windows...",
                "Налаштування правил Брандмауера Windows...",
                $"{AppDisplayName} успішно встановлено!",
                "Помилка: ",
                $"{AppDisplayName} успішно видалено.",
                $"{AppDisplayName} - Видалення"),

            new LangPack("ur", "اردو", true,
                $"سیٹ اپ وزرڈ - {AppVersion}",
                "تنصیب کا طریقہ:",
                $"معیاری تنصیب: C:\\Program Files\\{AppFolderName}",
                "پورٹ ایبل موڈ (.portable اور data/ فولڈر، رجسٹری کے بغیر)",
                "منزل فولڈر (ڈریگ اینڈ ڈراپ معاون):",
                "براؤز...",
                "ونڈوز ایکسپلورر سے کوئی بھی فولڈر براہ راست اس ونڈو میں کھینچ کر چھوڑیں",
                "انضمام کے اختیارات:",
                $"ڈیسک ٹاپ شارٹ کٹ بنائیں ({AppDisplayName}.lnk)",
                "ونڈوز اسٹارٹ مینو میں شامل کریں",
                "ونڈوز فائر وال استثناء شامل کریں (TCP/UDP)",
                "سرٹیفکیٹ STORM SERTIFICATE (SIGNATURE) رجسٹر کریں",
                $"تنصیب کے بعد {AppDisplayName} چلائیں",
                "طویل فائل پاتھ فعال کریں (Windows LongPathsEnabled)",
                ".pkg فائلوں کو STORM PS4 PKG SENDER سے منسلک کریں",
                "منسوخ", "بند کریں", "انسٹال کریں", "مکمل",
                "چلنے والے عمل روکے جا رہے ہیں...",
                "STORM SERTIFICATE (SIGNATURE) رجسٹر کیا جا رہا ہے...",
                $"{AppDisplayName} کی فائلیں نکالی جا رہی ہیں...",
                "شارٹ کٹس اور ونڈوز اندراج بنایا جا رہا ہے...",
                "ونڈوز فائر وال اصول ترتیب دیے جا رہے ہیں...",
                $"{AppDisplayName} کامیابی سے انسٹال ہو گیا!",
                "خرابی: ",
                $"{AppDisplayName} کو کامیابی سے ہٹا دیا گیا۔",
                $"{AppDisplayName} - ان انسٹال"),

            new LangPack("ar", "العربية", true,
                $"معالج التثبيت - {AppVersion}",
                "وضع التثبيت:",
                $"تثبيت قياسي في C:\\Program Files\\{AppFolderName}",
                "الوضع المحمول (.portable ومجلد data/ بدون السجل)",
                "مجلد الوجهة (يدعم السحب والإفلات):",
                "استعراض...",
                "اسحب أي مجلد من مستكشف Windows وأفلته داخل هذه النافذة",
                "خيارات التكامل:",
                $"إنشاء اختصار على سطح المكتب ({AppDisplayName}.lnk)",
                "إضافة إلى قائمة ابدأ في Windows",
                "إضافة استثناءات جدار حماية Windows (TCP/UDP)",
                "تسجيل شهادة STORM SERTIFICATE (SIGNATURE)",
                $"تشغيل {AppDisplayName} بعد التثبيت",
                "تمكين المسارات الطويلة (Windows LongPathsEnabled)",
                "ربط ملفات .pkg ببرنامج STORM PS4 PKG SENDER",
                "إلغاء", "إغلاق", "تثبيت", "تم",
                "جارٍ إيقاف العمليات قيد التشغيل...",
                "جارٍ تسجيل STORM SERTIFICATE (SIGNATURE)...",
                $"جارٍ استخراج ملفات {AppDisplayName}...",
                "جارٍ إنشاء الاختصارات والتسجيل في Windows...",
                "جارٍ إعداد قواعد جدار حماية Windows...",
                $"تم تثبيت {AppDisplayName} بنجاح!",
                "خطأ: ",
                $"تمت إزالة تثبيت {AppDisplayName}.",
                $"{AppDisplayName} - إزالة التثبيت"),

            new LangPack("hi", "हिन्दी", false,
                $"सेटअप विज़ार्ड - {AppVersion}",
                "इंस्टॉलेशन मोड:",
                $"मानक इंस्टॉलेशन (C:\\Program Files\\{AppFolderName})",
                "पोर्टेबल मोड (.portable और data/ फ़ोल्डर, बिना रजिस्ट्री)",
                "गंतव्य फ़ोल्डर (ड्रैग-एंड-ड्रॉप समर्थित):",
                "ब्राउज़...",
                "किसी भी फ़ोल्डर को सीधे इस विंडो में ड्रैग और ड्रॉप करें",
                "एकीकरण विकल्प:",
                $"डेस्कटॉप शॉर्टकट बनाएँ ({AppDisplayName}.lnk)",
                "Windows स्टार्ट मेनू में जोड़ें",
                "Windows फ़ायरवॉल अपवाद जोड़ें (TCP/UDP)",
                "प्रमाणपत्र STORM SERTIFICATE (SIGNATURE) पंजीकृत करें",
                $"इंस्टॉलेशन के बाद {AppDisplayName} चलाएँ",
                "लंबे फ़ाइल पथ सक्षम करें (Windows LongPathsEnabled)",
                ".pkg फ़ाइलों को STORM PS4 PKG SENDER से संबद्ध करें",
                "रद्द करें", "बंद करें", "इंस्टॉल करें", "पूर्ण",
                "चल रही प्रक्रियाएँ रोकी जा रही हैं...",
                "STORM SERTIFICATE (SIGNATURE) पंजीकृत हो रहा है...",
                $"{AppDisplayName} की फ़ाइलें निकाली जा रही हैं...",
                "शॉर्टकट और Windows पंजीकरण बनाया जा रहा है...",
                "Windows फ़ायरवॉल नियम सेट हो रहे हैं...",
                $"{AppDisplayName} सफलतापूर्वक इंस्टॉल हो गया!",
                "त्रुटि: ",
                $"{AppDisplayName} को सफलतापूर्वक हटा दिया गया।",
                $"{AppDisplayName} - अनइंस्टॉल"),

            new LangPack("bn", "বাংলা", false,
                $"সেটআপ উইজার্ড - {AppVersion}",
                "ইনস্টলেশন মোড:",
                $"স্ট্যান্ডার্ড ইনস্টলেশন (C:\\Program Files\\{AppFolderName})",
                "পোর্টেবল মোড (.portable ও data/ ফোল্ডার, রেজিস্ট্রি ছাড়া)",
                "গন্তব্য ফোল্ডার (ড্র্যাগ-অ্যান্ড-ড্রপ সমর্থিত):",
                "ব্রাউজ...",
                "Windows এক্সপ্লোরার থেকে যেকোনো ফোল্ডার এই উইন্ডোতে টেনে আনুন",
                "ইন্টিগ্রেশন বিকল্প:",
                $"ডেস্কটপ শর্টকাট তৈরি করুন ({AppDisplayName}.lnk)",
                "Windows স্টার্ট মেনুতে যোগ করুন",
                "Windows ফায়ারওয়াল ব্যতিক্রম যোগ করুন (TCP/UDP)",
                "STORM SERTIFICATE (SIGNATURE) সার্টিফিকেট নিবন্ধন করুন",
                $"ইনস্টল শেষে {AppDisplayName} চালু করুন",
                "দীর্ঘ ফাইল পাথ সক্রিয় করুন (Windows LongPathsEnabled)",
                ".pkg ফাইলগুলো STORM PS4 PKG SENDER এর সাথে যুক্ত করুন",
                "বাতিল", "বন্ধ করুন", "ইনস্টল করুন", "সম্পন্ন",
                "চলমান প্রসেস বন্ধ করা হচ্ছে...",
                "STORM SERTIFICATE (SIGNATURE) নিবন্ধন করা হচ্ছে...",
                $"{AppDisplayName} ফাইল এক্সট্রাক্ট করা হচ্ছে...",
                "শর্টকাট ও Windows নিবন্ধন তৈরি করা হচ্ছে...",
                "Windows ফায়ারওয়াল নিয়ম কনফিগার করা হচ্ছে...",
                $"{AppDisplayName} সফলভাবে ইনস্টল হয়েছে!",
                "ত্রুটি: ",
                $"{AppDisplayName} সফলভাবে আনইনস্টল হয়েছে।",
                $"{AppDisplayName} - আনইনস্টল"),

            new LangPack("ja", "日本語", false,
                $"セットアップウィザード - {AppVersion}",
                "インストールモード:",
                $"標準インストール (C:\\Program Files\\{AppFolderName})",
                "ポータブルモード (.portable と data/ を作成、レジストリ不使用)",
                "インストール先フォルダ (ドラッグ＆ドロップ対応):",
                "参照...",
                "Windows エクスプローラーからフォルダをこのウィンドウにドロップできます",
                "統合オプション:",
                $"デスクトップにショートカットを作成 ({AppDisplayName}.lnk)",
                "Windows スタートメニューに追加",
                "Windows ファイアウォール例外を追加 (TCP/UDP)",
                "証明書 STORM SERTIFICATE (SIGNATURE) を登録",
                $"完了後に {AppDisplayName} を起動",
                "長いファイルパスを有効にする (Windows LongPathsEnabled)",
                ".pkg ファイルを STORM PS4 PKG SENDER に関連付ける",
                "キャンセル", "閉じる", "インストール", "完了",
                "実行中のプロセスを終了しています...",
                "STORM SERTIFICATE (SIGNATURE) を登録しています...",
                $"{AppDisplayName} のファイルを展開しています...",
                "ショートカットと Windows 登録を作成しています...",
                "Windows ファイアウォール規則を設定しています...",
                $"{AppDisplayName} のインストールが完了しました！",
                "エラー: ",
                $"{AppDisplayName} をアンインストールしました。",
                $"{AppDisplayName} - アンインストール"),

            new LangPack("zh", "简体中文", false,
                $"安装向导 - {AppVersion}",
                "安装模式：",
                $"标准安装至 C:\\Program Files\\{AppFolderName}",
                "便携模式 (.portable 与 data/ 目录，不写注册表)",
                "目标文件夹（支持拖放）：",
                "浏览...",
                "可将任意文件夹从 Windows 资源管理器直接拖入此窗口",
                "系统集成选项：",
                $"创建桌面快捷方式 ({AppDisplayName}.lnk)",
                "添加到 Windows 开始菜单",
                "添加 Windows 防火墙例外规则 (TCP/UDP)",
                "注册统一证书 STORM SERTIFICATE (SIGNATURE)",
                $"安装完成后启动 {AppDisplayName}",
                "启用长文件路径支持 (Windows LongPathsEnabled)",
                "将 .pkg 文件关联到 STORM PS4 PKG SENDER",
                "取消", "关闭", "安装", "完成",
                "正在停止运行中的进程...",
                "正在注册 STORM SERTIFICATE (SIGNATURE)...",
                $"正在解压 {AppDisplayName} 文件...",
                "正在创建快捷方式与 Windows 注册项...",
                "正在配置 Windows 防火墙规则...",
                $"{AppDisplayName} 安装成功！",
                "错误: ",
                $"{AppDisplayName} 已卸载。",
                $"{AppDisplayName} - 卸载")
        };

        public InstallerForm()
        {
            try { SetCurrentProcessExplicitAppUserModelID("STORM.PS4_PKG_SENDER.INSTALLER"); } catch { }
            detectedInstallLocation = DetectExistingInstall();
            LoadEmbeddedAssets();
            InitializeComponent();
            DetectAndApplyDefaultLanguage();
            ApplyFont("Century Gothic", isPreview: false);
            ApplyTheme("MIDNIGHT", isPreview: false);
            ApplyAccent(0, isPreview: false);
            ApplyEcosystemProfileDefaults();
        }

        private static readonly string[] CanonicalAccentHex =
        {
            "#8b5cf6", "#06b6d4", "#3b82f6", "#6366f1", "#14b8a6", "#10b981", "#84cc16",
            "#f59e0b", "#f97316", "#ef4444", "#f43f5e", "#ec4899", "#e2e8f0"
        };

        private static readonly Color[] AccentPalette =
        {
            Color.FromArgb(139, 92, 246), Color.FromArgb(6, 182, 212), Color.FromArgb(59, 130, 246),
            Color.FromArgb(99, 102, 241), Color.FromArgb(20, 184, 166), Color.FromArgb(16, 185, 129),
            Color.FromArgb(132, 204, 22), Color.FromArgb(245, 158, 11), Color.FromArgb(249, 115, 22),
            Color.FromArgb(239, 68, 68), Color.FromArgb(244, 63, 94), Color.FromArgb(236, 72, 153),
            Color.FromArgb(226, 232, 240)
        };

        private static readonly (Color Top, Color Bot)[] AccentButtonGradients =
        {
            (Color.FromArgb(124, 58, 237), Color.FromArgb(109, 40, 217)), // Violet
            (Color.FromArgb(14, 116, 144), Color.FromArgb(21, 94, 117)),  // Cyan
            (Color.FromArgb(37, 99, 235), Color.FromArgb(29, 78, 216)),   // Blue
            (Color.FromArgb(79, 70, 229), Color.FromArgb(67, 56, 202)),   // Indigo
            (Color.FromArgb(15, 118, 110), Color.FromArgb(17, 94, 89)),   // Teal
            (Color.FromArgb(4, 120, 87), Color.FromArgb(6, 95, 70)),      // Emerald
            (Color.FromArgb(77, 124, 15), Color.FromArgb(63, 98, 18)),    // Lime
            (Color.FromArgb(180, 83, 9), Color.FromArgb(146, 64, 14)),    // Amber
            (Color.FromArgb(194, 65, 12), Color.FromArgb(154, 52, 18)),   // Orange
            (Color.FromArgb(220, 38, 38), Color.FromArgb(185, 28, 28)),   // Crimson
            (Color.FromArgb(225, 29, 72), Color.FromArgb(190, 18, 60)),   // Rose
            (Color.FromArgb(219, 39, 119), Color.FromArgb(190, 24, 93)),  // Pink
            (Color.FromArgb(71, 85, 105), Color.FromArgb(51, 65, 85))     // Platinum
        };

        private static readonly Color[] ThemeSwatches =
        {
            Color.FromArgb(13, 11, 24),   // MIDNIGHT
            Color.FromArgb(4, 5, 8),      // NIGHT
            Color.FromArgb(17, 19, 24),   // DARK
            Color.FromArgb(244, 246, 251),// DAY
            Color.FromArgb(14, 19, 36),   // FANTASY
            Color.FromArgb(11, 10, 16),   // CYBERPUNK
            Color.FromArgb(12, 10, 8),    // WARHAMMER 40K
            Color.FromArgb(9, 19, 24),    // ELEMENTAL
            Color.FromArgb(7, 11, 26)     // STORM
        };

        private static string GetEcosystemProfilePath()
        {
            string appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
            return Path.Combine(appData, "STORM", "ecosystem_profile.json");
        }

        private void ApplyEcosystemProfileDefaults()
        {
            try
            {
                string path = GetEcosystemProfilePath();
                if (!File.Exists(path)) return;
                var node = JsonNode.Parse(File.ReadAllText(path)) as JsonObject;
                if (node == null) return;

                string? lang = node["language"]?.GetValue<string>();
                if (!string.IsNullOrWhiteSpace(lang) && !lang.Equals("auto", StringComparison.OrdinalIgnoreCase))
                {
                    int li = Array.FindIndex(Languages, l => l.Code.Equals(lang, StringComparison.OrdinalIgnoreCase));
                    if (li >= 0)
                    {
                        _committedLangIndex = li;
                        cmbLang.SetCommittedIndex(li);
                        ApplyLanguage(Languages[li], isPreview: false);
                    }
                }

                string? themeRaw = node["theme"]?.GetValue<string>();
                if (!string.IsNullOrWhiteSpace(themeRaw))
                {
                    string mapped = themeRaw.Trim().ToLowerInvariant() switch
                    {
                        "midnight" => "MIDNIGHT",
                        "night" => "NIGHT",
                        "dark" => "DARK",
                        "day" => "DAY",
                        "fantasy" => "FANTASY",
                        "cyberpunk" => "CYBERPUNK",
                        "warhammer" or "warhammer 40k" => "WARHAMMER 40K",
                        "elemental" => "ELEMENTAL",
                        "storm" or "matrix" => "STORM",
                        _ => "MIDNIGHT"
                    };
                    int ti = cmbTheme.Items.IndexOf(mapped);
                    if (ti >= 0)
                    {
                        cmbTheme.SetCommittedIndex(ti);
                        ApplyTheme(mapped, isPreview: false);
                    }
                }

                string? accentRaw = node["accent"]?.GetValue<string>();
                if (!string.IsNullOrWhiteSpace(accentRaw))
                {
                    string norm = accentRaw.Trim().ToLowerInvariant();
                    if (norm == "#00ff66") norm = "#10b981";
                    int ai = Array.FindIndex(CanonicalAccentHex, h => h.Equals(norm, StringComparison.OrdinalIgnoreCase));
                    if (ai >= 0)
                    {
                        cmbAccent.SetCommittedIndex(ai);
                        ApplyAccent(ai, isPreview: false);
                    }
                }

                string? fontRaw = node["font"]?.GetValue<string>();
                if (!string.IsNullOrWhiteSpace(fontRaw))
                {
                    string mappedFont = fontRaw.Trim() switch
                    {
                        "Rajdhani" => "Orbitron",
                        "Cascadia Code" => "Fira Code",
                        var f => f
                    };
                    int fi = Array.FindIndex(CanonicalFonts, f => f.Equals(mappedFont, StringComparison.OrdinalIgnoreCase));
                    if (fi >= 0)
                    {
                        cmbFont.SetCommittedIndex(fi);
                        ApplyFont(CanonicalFonts[fi], isPreview: false);
                    }
                }
            }
            catch { }
        }

        private void SaveEcosystemProfileNonClobbering()
        {
            try
            {
                string path = GetEcosystemProfilePath();
                string? dir = Path.GetDirectoryName(path);
                if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                JsonObject obj = new();
                if (File.Exists(path))
                {
                    try
                    {
                        if (JsonNode.Parse(File.ReadAllText(path)) is JsonObject existing)
                            obj = existing;
                    }
                    catch { }
                }
                string themeId = _committedTheme.Trim().ToUpperInvariant() switch
                {
                    "WARHAMMER 40K" => "warhammer",
                    var t => t.ToLowerInvariant()
                };
                obj["theme"] = themeId;
                obj["accent"] = CanonicalAccentHex[Math.Clamp(_committedAccentIndex, 0, CanonicalAccentHex.Length - 1)].ToUpperInvariant();
                obj["font"] = _committedFont;
                obj["language"] = currentPack.Code;
                obj["designSystem"] = "STORM HYPER VELVET 2.0.0";
                obj["updatedBy"] = AppDisplayName;
                string tmp = path + ".tmp";
                File.WriteAllText(tmp, obj.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
                File.Move(tmp, path, overwrite: true);
            }
            catch { }
        }

        private Font? GetDropdownItemFont(int index)
        {
            if (index < 0 || index >= CanonicalFonts.Length) return null;
            if (_dropdownFontCache.TryGetValue(index, out var cached)) return cached;
            try
            {
                var spec = ResolveFontSpec(CanonicalFonts[index]);
                Font f;
                if (spec.EmbeddedFamily != null)
                {
                    f = new Font(spec.EmbeddedFamily, 8.8f, FontStyle.Regular);
                }
                else
                {
                    using var ff = new FontFamily(spec.SystemName);
                    f = new Font(ff, 8.8f, FontStyle.Regular);
                }
                _dropdownFontCache[index] = f;
                return f;
            }
            catch { return null; }
        }

        private static readonly string[] CanonicalFonts =
        {
            "Century Gothic", "Inter Variable", "Plus Jakarta Sans", "Geist Sans", "Manrope",
            "Outfit", "Montserrat", "Rubik", "Orbitron", "JetBrains Mono", "Fira Code"
        };

        private static readonly HashSet<string> InstalledFontNames = BuildInstalledFontSet();

        private static HashSet<string> BuildInstalledFontSet()
        {
            var set = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            try
            {
                using var col = new System.Drawing.Text.InstalledFontCollection();
                foreach (var fam in col.Families) set.Add(fam.Name);
            }
            catch { }
            return set;
        }

        private static string ResolveSystemFont(params string[] candidates)
        {
            foreach (var name in candidates)
            {
                if (InstalledFontNames.Contains(name)) return name;
            }
            return "Segoe UI";
        }

        private static (FontFamily? EmbeddedFamily, string SystemName) ResolveFontSpec(string fontLabel)
        {
            return fontLabel switch
            {
                "Century Gothic" => (null, ResolveSystemFont("Century Gothic", "Trebuchet MS")),
                "Inter Variable" => (EmbeddedFonts.TryGet("Inter"), ResolveSystemFont("Inter", "Segoe UI")),
                // Plus Jakarta Sans, Outfit, Rajdhani lack Cyrillic upstream -> use distinct full-Cyrillic Windows fonts in WinForms GDI
                "Plus Jakarta Sans" => (null, ResolveSystemFont("Bahnschrift", "Trebuchet MS", "Segoe UI")),
                "Geist Sans" => (EmbeddedFonts.TryGet("Geist"), ResolveSystemFont("Geist", "Calibri", "Segoe UI")),
                "Manrope" => (EmbeddedFonts.TryGet("Manrope"), ResolveSystemFont("Manrope", "Corbel", "Segoe UI")),
                "Outfit" => (null, ResolveSystemFont("Candara", "Georgia", "Segoe UI")),
                "Montserrat" => (EmbeddedFonts.TryGet("Montserrat"), ResolveSystemFont("Montserrat", "Trebuchet MS", "Segoe UI")),
                "Rubik" => (EmbeddedFonts.TryGet("Rubik"), ResolveSystemFont("Rubik", "Verdana", "Segoe UI")),
                "Orbitron" => (EmbeddedFonts.TryGet("Orbitron"), ResolveSystemFont("Orbitron", "Franklin Gothic Medium", "Segoe UI")),
                "JetBrains Mono" => (EmbeddedFonts.TryGet("JetBrains Mono"), ResolveSystemFont("JetBrains Mono", "Consolas", "Courier New")),
                "Fira Code" => (EmbeddedFonts.TryGet("Fira Code"), ResolveSystemFont("Fira Code", "Cascadia Mono", "Consolas", "Courier New")),
                _ => (null, ResolveSystemFont("Century Gothic", "Segoe UI"))
            };
        }

        private static string ResolveFontFamilyName(string fontLabel)
        {
            var spec = ResolveFontSpec(fontLabel);
            return spec.EmbeddedFamily?.Name ?? spec.SystemName;
        }

        private Font CreateOwnedFont(List<Font> bucket, (FontFamily? EmbeddedFamily, string SystemName) spec, float size, FontStyle style = FontStyle.Regular)
        {
            Font f;
            try
            {
                if (spec.EmbeddedFamily != null)
                {
                    FontStyle actual = spec.EmbeddedFamily.IsStyleAvailable(style) ? style : FontStyle.Regular;
                    f = new Font(spec.EmbeddedFamily, size, actual);
                }
                else
                {
                    using var ff = new FontFamily(spec.SystemName);
                    FontStyle actual = ff.IsStyleAvailable(style) ? style : FontStyle.Regular;
                    f = new Font(ff, size, actual);
                }
            }
            catch
            {
                f = new Font("Segoe UI", size, FontStyle.Regular);
            }
            bucket.Add(f);
            return f;
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                foreach (var f in _contentFonts) f.Dispose();
                _contentFonts.Clear();
                foreach (var f in _chromeFonts) f.Dispose();
                _chromeFonts.Clear();
                foreach (var f in _dropdownFontCache.Values) f.Dispose();
                _dropdownFontCache.Clear();
                _headerLogoBitmap?.Dispose();
                _headerLogoBitmap = null;
                _stormBrandBitmap?.Dispose();
                _stormBrandBitmap = null;
            }
            base.Dispose(disposing);
        }

        internal static string MapCultureToLanguageCode(CultureInfo? ui)
        {
            if (ui == null || string.IsNullOrWhiteSpace(ui.Name))
            {
                ui = CultureInfo.InstalledUICulture;
            }
            string name = ui?.Name ?? "";
            if (name.StartsWith("pt", StringComparison.OrdinalIgnoreCase)) return "pt-BR";
            if (name.StartsWith("zh", StringComparison.OrdinalIgnoreCase)) return "zh";
            string two = (ui?.TwoLetterISOLanguageName ?? "").ToLowerInvariant();
            foreach (var lp in Languages)
            {
                if (lp.Code.Equals(two, StringComparison.OrdinalIgnoreCase)) return lp.Code;
            }
            return "en";
        }

        internal static string DetectOsLanguageCode()
            => MapCultureToLanguageCode(CultureInfo.CurrentUICulture);

        internal static LangPack FindPack(string code)
        {
            foreach (var lp in Languages)
            {
                if (lp.Code.Equals(code, StringComparison.OrdinalIgnoreCase)) return lp;
            }
            return Languages[1]; // en
        }

        private static string? DetectExistingInstall()
        {
            foreach (var sub in new[] { UninstallSubKey, @"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM_PS4_PKG_SENDER" })
            {
                try
                {
                    using var k = Registry.CurrentUser.OpenSubKey(sub);
                    var loc = k?.GetValue("InstallLocation") as string;
                    if (!string.IsNullOrWhiteSpace(loc)) return loc;
                }
                catch { }
            }
            return null;
        }

        internal static string GetDefaultStandardPath(string? existing)
        {
            if (!string.IsNullOrWhiteSpace(existing)) return existing;
            return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), AppFolderName);
        }

        private void LoadEmbeddedAssets()
        {
            try
            {
                var asm = Assembly.GetExecutingAssembly();
                foreach (var name in asm.GetManifestResourceNames())
                {
                    if (name.EndsWith("app.ico", StringComparison.OrdinalIgnoreCase))
                    {
                        using var s = asm.GetManifestResourceStream(name);
                        if (s != null) this.Icon = new Icon(s);
                    }
                    else if (name.EndsWith("app_icon.png", StringComparison.OrdinalIgnoreCase))
                    {
                        using var s = asm.GetManifestResourceStream(name);
                        if (s != null)
                        {
                            using var ms = new MemoryStream();
                            s.CopyTo(ms);
                            ms.Position = 0;
                            using var fullBmp = new Bitmap(ms);
                            _headerLogoBitmap = new Bitmap(56, 56);
                            using var g = Graphics.FromImage(_headerLogoBitmap);
                            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                            g.SmoothingMode = SmoothingMode.AntiAlias;
                            g.DrawImage(fullBmp, 0, 0, 56, 56);
                        }
                    }
                }
            }
            catch { }
            _stormBrandBitmap = CreateStormBrandBitmap(54);
        }

        private static Bitmap CreateStormBrandBitmap(int size)
        {
            int hi = size * 4;
            using var raw = new Bitmap(hi, hi, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
            using (var g = Graphics.FromImage(raw))
            {
                g.SmoothingMode = SmoothingMode.HighQuality;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                g.Clear(Color.Transparent);

                // Clean frameless red-black STORM SOFT hexagonal shield + crimson lightning bolt (Rule 4)
                var hex = new PointF[]
                {
                    new(hi * 0.50f, hi * 0.05f),
                    new(hi * 0.90f, hi * 0.27f),
                    new(hi * 0.90f, hi * 0.73f),
                    new(hi * 0.50f, hi * 0.95f),
                    new(hi * 0.10f, hi * 0.73f),
                    new(hi * 0.10f, hi * 0.27f),
                };
                using (var bgGrad = new LinearGradientBrush(new RectangleF(0, 0, hi, hi),
                    Color.FromArgb(255, 26, 10, 14), Color.FromArgb(255, 8, 8, 12), 135f))
                {
                    g.FillPolygon(bgGrad, hex);
                }
                using (var rimPen = new Pen(Color.FromArgb(255, 220, 38, 38), hi * 0.042f))
                {
                    rimPen.LineJoin = LineJoin.Round;
                    g.DrawPolygon(rimPen, hex);
                }
                var bolt = new PointF[]
                {
                    new(hi * 0.57f, hi * 0.16f),
                    new(hi * 0.30f, hi * 0.54f),
                    new(hi * 0.49f, hi * 0.54f),
                    new(hi * 0.42f, hi * 0.85f),
                    new(hi * 0.71f, hi * 0.45f),
                    new(hi * 0.52f, hi * 0.45f),
                };
                using (var boltGrad = new LinearGradientBrush(new RectangleF(hi * 0.28f, hi * 0.16f, hi * 0.45f, hi * 0.70f),
                    Color.FromArgb(255, 255, 56, 76), Color.FromArgb(255, 185, 28, 28), 90f))
                {
                    g.FillPolygon(boltGrad, bolt);
                }
                using (var hiPen = new Pen(Color.FromArgb(200, 255, 180, 186), hi * 0.015f))
                {
                    hiPen.LineJoin = LineJoin.Round;
                    g.DrawPolygon(hiPen, bolt);
                }
            }
            var dst = new Bitmap(size, size, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
            using (var dg = Graphics.FromImage(dst))
            {
                dg.InterpolationMode = InterpolationMode.HighQualityBicubic;
                dg.SmoothingMode = SmoothingMode.HighQuality;
                dg.Clear(Color.Transparent);
                dg.DrawImage(raw, 0, 0, size, size);
            }
            return dst;
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            try
            {
                int dark = isDayTheme ? 0 : 1;
                DwmSetWindowAttribute(this.Handle, 20, ref dark, sizeof(int));
                DragAcceptFiles(this.Handle, true);
                ChangeWindowMessageFilterEx(this.Handle, WM_DROPFILES, MSGFLT_ALLOW, IntPtr.Zero);
                ChangeWindowMessageFilterEx(this.Handle, WM_COPYDATA, MSGFLT_ALLOW, IntPtr.Zero);
                ChangeWindowMessageFilterEx(this.Handle, WM_COPYGLOBALDATA, MSGFLT_ALLOW, IntPtr.Zero);
                ChangeWindowMessageFilter(WM_DROPFILES, MSGFLT_ALLOW);
                ChangeWindowMessageFilter(WM_COPYDATA, MSGFLT_ALLOW);
                ChangeWindowMessageFilter(WM_COPYGLOBALDATA, MSGFLT_ALLOW);
            }
            catch { }
        }

        protected override void WndProc(ref Message m)
        {
            if (m.Msg == (int)WM_DROPFILES)
            {
                IntPtr hDrop = m.WParam;
                uint count = DragQueryFile(hDrop, 0xFFFFFFFF, null, 0);
                if (count > 0)
                {
                    var sb = new System.Text.StringBuilder(1024);
                    DragQueryFile(hDrop, 0, sb, sb.Capacity);
                    string droppedPath = sb.ToString();
                    if (!string.IsNullOrEmpty(droppedPath))
                    {
                        if (File.Exists(droppedPath))
                            droppedPath = Path.GetDirectoryName(droppedPath) ?? droppedPath;
                        txtInstallPath.Text = Path.Combine(droppedPath, AppFolderName);
                    }
                }
                DragFinish(hDrop);
                return;
            }
            base.WndProc(ref m);
        }

        public static Color ResolveOpaqueBackColor(Control? control, Color fallback)
        {
            for (Control? cur = control; cur != null; cur = cur.Parent)
            {
                if (cur.BackColor != Color.Transparent && cur.BackColor.A == 255)
                    return cur.BackColor;
            }
            return fallback;
        }

        public static GraphicsPath GetRoundedRectPath(Rectangle rect, int radius)
        {
            var path = new GraphicsPath();
            int d = radius * 2;
            path.AddArc(rect.X, rect.Y, d, d, 180, 90);
            path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
            path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
            path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        private void InitializeComponent()
        {
            this.Text = AppDisplayName;
            const int BaseOptionCount = 5;
            const int OptionStartY = 192;
            const int OptionHeight = 26;
            const int OptionStepY = 28;
            const int OptionCount = 7;
            int extraH = Math.Max(0, OptionCount - BaseOptionCount) * OptionStepY;
            this.ClientSize = new Size(840, 580 + extraH);
            this.StartPosition = FormStartPosition.CenterScreen;
            this.FormBorderStyle = FormBorderStyle.FixedDialog;
            this.MaximizeBox = false;
            this.AllowDrop = true;
            this.BackColor = Color.FromArgb(13, 11, 24);
            this.ForeColor = Color.FromArgb(248, 250, 252);
            this.Font = new Font("Century Gothic", 9.3f, FontStyle.Regular);

            headerPanel = new Panel
            {
                Location = new Point(0, 0),
                Size = new Size(840, 92),
                BackColor = Color.FromArgb(20, 16, 38)
            };
            headerPanel.Paint += (s, e) =>
            {
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                e.Graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
                if (_headerLogoBitmap != null)
                {
                    // App icon strictly in top-right of header, clean without frame/border (Rule 4)
                    e.Graphics.DrawImage(_headerLogoBitmap, new Rectangle(766, 18, 54, 54));
                }
                using var p = new Pen(currentAccent, 2f);
                e.Graphics.DrawLine(p, 0, headerPanel.Height - 1, headerPanel.Width, headerPanel.Height - 1);
            };

            lblTitle = new Label
            {
                Text = AppDisplayName,
                Font = new Font("Century Gothic", 15.0f, FontStyle.Bold),
                ForeColor = Color.White,
                AutoSize = true,
                UseMnemonic = false,
                Location = new Point(22, 18)
            };
            headerPanel.Controls.Add(lblTitle);

            lblSubtitle = new Label
            {
                Text = $"Setup Wizard - {AppVersion}",
                Font = new Font("Century Gothic", 9.0f, FontStyle.Regular),
                ForeColor = Color.FromArgb(167, 139, 250),
                AutoSize = true,
                UseMnemonic = false,
                Location = new Point(24, 48)
            };
            headerPanel.Controls.Add(lblSubtitle);

            cmbLang = new StormComboBox
            {
                Location = new Point(358, 16),
                Size = new Size(192, 24),
                BackColor = Color.FromArgb(30, 24, 56),
                ForeColor = Color.White
            };
            foreach (var lp in Languages) cmbLang.Items.Add(lp.Endonym);
            cmbLang.HoverPreviewChanged += idx =>
                ApplyLanguage(Languages[Math.Clamp(idx, 0, Languages.Length - 1)], isPreview: true);
            cmbLang.CommittedIndexChanged += idx =>
            {
                _committedLangIndex = Math.Clamp(idx, 0, Languages.Length - 1);
                ApplyLanguage(Languages[_committedLangIndex], isPreview: false);
            };
            cmbLang.PreviewReverted += _ =>
                ApplyLanguage(Languages[_committedLangIndex], isPreview: false);
            headerPanel.Controls.Add(cmbLang);

            cmbTheme = new StormComboBox
            {
                Location = new Point(556, 16),
                Size = new Size(190, 24),
                BackColor = Color.FromArgb(30, 24, 56),
                ForeColor = Color.White,
                SwatchResolver = idx => (idx >= 0 && idx < ThemeSwatches.Length) ? ThemeSwatches[idx] : null
            };
            cmbTheme.Items.AddRange(new object[] { "MIDNIGHT", "NIGHT", "DARK", "DAY", "FANTASY", "CYBERPUNK", "WARHAMMER 40K", "ELEMENTAL", "STORM" });
            cmbTheme.SetCommittedIndex(0);
            cmbTheme.HoverPreviewChanged += idx =>
                ApplyTheme(cmbTheme.Items[idx]?.ToString() ?? _committedTheme, isPreview: true);
            cmbTheme.CommittedIndexChanged += idx =>
            {
                _committedTheme = cmbTheme.Items[idx]?.ToString() ?? "MIDNIGHT";
                ApplyTheme(_committedTheme, isPreview: false);
            };
            cmbTheme.PreviewReverted += _ =>
                ApplyTheme(_committedTheme, isPreview: false);
            headerPanel.Controls.Add(cmbTheme);

            cmbAccent = new StormComboBox
            {
                Location = new Point(358, 48),
                Size = new Size(192, 24),
                BackColor = Color.FromArgb(30, 24, 56),
                ForeColor = Color.White,
                SwatchIsCircle = true,
                SwatchResolver = idx => (idx >= 0 && idx < AccentPalette.Length) ? AccentPalette[idx] : null
            };
            cmbAccent.Items.AddRange(new object[]
            {
                "Violet (#8B5CF6)", "Cyan (#06B6D4)", "Electric Blue (#3B82F6)", "Royal Indigo (#6366F1)",
                "Teal Mint (#14B8A6)", "Emerald Green (#10B981)", "Neon Lime (#84CC16)",
                "Amber Gold (#F59E0B)", "Solar Orange (#F97316)", "Crimson Red (#EF4444)", "Rose Pink (#F43F5E)",
                "Magenta Fuchsia (#EC4899)", "Platinum Silver (#E2E8F0)"
            });
            cmbAccent.SetCommittedIndex(0);
            cmbAccent.HoverPreviewChanged += idx => ApplyAccent(idx, isPreview: true);
            cmbAccent.CommittedIndexChanged += idx =>
            {
                _committedAccentIndex = Math.Clamp(idx, 0, AccentPalette.Length - 1);
                ApplyAccent(_committedAccentIndex, isPreview: false);
            };
            cmbAccent.PreviewReverted += _ => ApplyAccent(_committedAccentIndex, isPreview: false);
            headerPanel.Controls.Add(cmbAccent);

            cmbFont = new StormComboBox
            {
                Location = new Point(556, 48),
                Size = new Size(190, 24),
                BackColor = Color.FromArgb(30, 24, 56),
                ForeColor = Color.White,
                ItemFontResolver = GetDropdownItemFont
            };
            cmbFont.Items.AddRange(CanonicalFonts);
            cmbFont.SetCommittedIndex(0);
            cmbFont.HoverPreviewChanged += idx =>
                ApplyFont(cmbFont.Items[idx]?.ToString() ?? _committedFont, isPreview: true);
            cmbFont.CommittedIndexChanged += idx =>
            {
                _committedFont = cmbFont.Items[idx]?.ToString() ?? "Century Gothic";
                ApplyFont(_committedFont, isPreview: false);
            };
            cmbFont.PreviewReverted += _ =>
                ApplyFont(_committedFont, isPreview: false);
            headerPanel.Controls.Add(cmbFont);
            this.Controls.Add(headerPanel);

            bodyPanel = new Panel
            {
                Location = new Point(22, 102),
                Size = new Size(796, 408 + extraH),
                BackColor = Color.FromArgb(13, 11, 24)
            };
            bodyPanel.Paint += (s, e) =>
            {
                if (_stormBrandBitmap != null)
                {
                    e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                    e.Graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
                    // Red-black STORM SOFT logo strictly aligned under header app icon (22 + 744 = 766), exact same 54x54 size, frameless (Rule 4)
                    e.Graphics.DrawImage(_stormBrandBitmap, new Rectangle(744, 14, 54, 54));
                }
            };

            lblModeTitle = new Label { Font = new Font("Century Gothic", 9.5f, FontStyle.Bold), Location = new Point(0, 0), UseMnemonic = false, AutoSize = false, Size = new Size(724, 22) };
            bodyPanel.Controls.Add(lblModeTitle);

            rbStandard = new StormRadioButton { Checked = true, Location = new Point(8, 24), Size = new Size(720, 24), BackColor = Color.FromArgb(13, 11, 24), ForeColor = Color.White };
            rbStandard.CheckedChanged += Mode_CheckedChanged;
            bodyPanel.Controls.Add(rbStandard);

            rbPortable = new StormRadioButton { Checked = false, Location = new Point(8, 50), Size = new Size(720, 24), BackColor = Color.FromArgb(13, 11, 24), ForeColor = Color.White };
            rbPortable.CheckedChanged += Mode_CheckedChanged;
            bodyPanel.Controls.Add(rbPortable);

            lblPathTitle = new Label { Font = new Font("Century Gothic", 9.5f, FontStyle.Bold), Location = new Point(0, 82), UseMnemonic = false, AutoSize = false, Size = new Size(792, 22) };
            bodyPanel.Controls.Add(lblPathTitle);

            txtInstallPath = new StormTextBox
            {
                Text = GetDefaultStandardPath(detectedInstallLocation),
                Location = new Point(4, 103),
                Size = new Size(656, 32),
                BackColor = Color.FromArgb(13, 11, 24),
                InputBackColor = Color.FromArgb(24, 20, 44),
                ForeColor = Color.White,
                Font = new Font("Century Gothic", 9.5f, FontStyle.Regular)
            };
            bodyPanel.Controls.Add(txtInstallPath);

            btnBrowse = new VolumetricButton { Location = new Point(668, 103), Size = new Size(124, 32), BackColor = Color.FromArgb(13, 11, 24), ForeColor = Color.White };
            btnBrowse.Click += BtnBrowse_Click;
            bodyPanel.Controls.Add(btnBrowse);

            lblDropHint = new Label { Font = new Font("Century Gothic", 8.4f, FontStyle.Italic), Location = new Point(4, 138), UseMnemonic = false, AutoSize = false, Size = new Size(788, 20) };
            bodyPanel.Controls.Add(lblDropHint);

            lblOptionsTitle = new Label { Font = new Font("Century Gothic", 9.5f, FontStyle.Bold), Location = new Point(0, 164), UseMnemonic = false, AutoSize = false, Size = new Size(792, 22) };
            bodyPanel.Controls.Add(lblOptionsTitle);

            // Single vertical column (STORM Law 62): canonical 5 options first, unique options strictly below
            chkDesktop = new StormCheckBox { Checked = true };
            chkStartMenu = new StormCheckBox { Checked = true };
            chkFirewall = new StormCheckBox { Checked = true };
            chkInstallCert = new StormCheckBox { Checked = true };
            chkRunAfter = new StormCheckBox { Checked = true };
            chkLongPaths = new StormCheckBox { Checked = true };
            chkAssocPkg = new StormCheckBox { Checked = true };
            StormCheckBox[] allOptions = new[]
            {
                chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssocPkg
            };
            for (int i = 0; i < allOptions.Length; i++)
            {
                allOptions[i].Location = new Point(8, OptionStartY + i * OptionStepY);
                allOptions[i].Size = new Size(784, OptionHeight);
                allOptions[i].BackColor = Color.FromArgb(13, 11, 24);
                bodyPanel.Controls.Add(allOptions[i]);
            }

            progressBar = new StormProgressBar
            {
                Location = new Point(4, 340 + extraH),
                Size = new Size(788, 16),
                BackColor = Color.FromArgb(13, 11, 24),
                TrackBackColor = Color.FromArgb(24, 20, 44),
                AccentColor = currentAccent,
                Visible = false
            };
            bodyPanel.Controls.Add(progressBar);

            lblStatus = new Label { Text = "", Location = new Point(4, 360 + extraH), Size = new Size(708, 24), Font = new Font("Century Gothic", 9.0f, FontStyle.Bold), UseMnemonic = false, Visible = false };
            bodyPanel.Controls.Add(lblStatus);

            lblPercent = new Label
            {
                Text = "0%",
                Location = new Point(712, 360 + extraH),
                Size = new Size(80, 24),
                Font = new Font("Century Gothic", 9.0f, FontStyle.Bold),
                TextAlign = ContentAlignment.TopRight,
                UseMnemonic = false,
                Visible = false
            };
            bodyPanel.Controls.Add(lblPercent);
            progressBar.DisplayPercentChanged += pct =>
            {
                if (!IsDisposed && lblPercent != null) lblPercent.Text = $"{pct}%";
            };
            this.Controls.Add(bodyPanel);

            bottomPanel = new Panel { Dock = DockStyle.Bottom, Height = 64, BackColor = Color.FromArgb(20, 16, 38) };
            btnCancel = new VolumetricButton { Location = new Point(516, 13), Size = new Size(130, 38), ForeColor = Color.White };
            btnCancel.Click += (s, e) =>
            {
                if (isInstalling && _installCts != null && !_installCts.IsCancellationRequested)
                {
                    btnCancel.Enabled = false;
                    _installCts.Cancel();
                    return;
                }
                this.Close();
            };
            bottomPanel.Controls.Add(btnCancel);

            btnInstall = new VolumetricButton { Location = new Point(658, 13), Size = new Size(160, 38), IsPrimary = true, ForeColor = Color.White, Font = new Font("Century Gothic", 9.8f, FontStyle.Bold) };
            btnInstall.Click += BtnInstall_Click;
            bottomPanel.Controls.Add(btnInstall);
            this.Controls.Add(bottomPanel);
        }

        private void DetectAndApplyDefaultLanguage()
        {
            string code = DetectOsLanguageCode();
            int idx = Array.FindIndex(Languages, l => l.Code.Equals(code, StringComparison.OrdinalIgnoreCase));
            if (idx < 0) idx = Array.FindIndex(Languages, l => l.Code == "en");
            _committedLangIndex = idx;
            cmbLang.SetCommittedIndex(idx);
            ApplyLanguage(Languages[idx], isPreview: false);
        }

        private void ApplyLanguage(LangPack lp, bool isPreview = false)
        {
            if (!isPreview) currentPack = lp;
            var rtl = lp.Rtl ? RightToLeft.Yes : RightToLeft.No;
            lblSubtitle.Text = lp.Subtitle;
            lblModeTitle.Text = lp.ModeTitle;
            rbStandard.Text = lp.ModeStandard;
            rbPortable.Text = lp.ModePortable;
            lblPathTitle.Text = lp.PathTitle;
            btnBrowse.Text = lp.Browse;
            lblDropHint.Text = lp.DropHint;
            lblOptionsTitle.Text = lp.OptionsTitle;
            chkDesktop.Text = lp.OptDesktop;
            chkStartMenu.Text = lp.OptStartMenu;
            chkFirewall.Text = lp.OptFirewall;
            chkInstallCert.Text = lp.OptCert;
            chkRunAfter.Text = lp.OptRunAfter;
            chkLongPaths.Text = lp.OptLongPaths;
            chkAssocPkg.Text = lp.OptAssocPkg;
            btnCancel.Text = isCompleted ? lp.CloseBtn : lp.Cancel;
            btnInstall.Text = isCompleted ? lp.DoneBtn : lp.Install;

            foreach (Control c in new Control[]
            {
                lblModeTitle, rbStandard, rbPortable, lblPathTitle, lblDropHint, lblOptionsTitle,
                chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssocPkg, lblStatus,
                lblPercent, progressBar, btnBrowse, btnCancel, btnInstall
            })
            {
                if (c.RightToLeft != rtl) c.RightToLeft = rtl;
            }
            lblStatus.Left = lp.Rtl ? 84 : 4;
            lblPercent.Left = lp.Rtl ? 4 : 712;
            lblPercent.TextAlign = lp.Rtl ? ContentAlignment.TopLeft : ContentAlignment.TopRight;
            progressBar.Invalidate();
            if (lblSubtitle.RightToLeft != rtl) lblSubtitle.RightToLeft = rtl;
            btnBrowse.Invalidate(); btnCancel.Invalidate(); btnInstall.Invalidate();
            rbStandard.Invalidate(); rbPortable.Invalidate();
            foreach (var cb in new[] { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssocPkg })
                cb.Invalidate();
        }

        private void ApplyTheme(string theme, bool isPreview = false)
        {
            if (!isPreview) _committedTheme = theme;
            isDayTheme = string.Equals(theme, "DAY", StringComparison.OrdinalIgnoreCase);
            (Color bg, Color hdr, Color fg, Color inputBg) = theme switch
            {
                "NIGHT" => (Color.FromArgb(4, 5, 8), Color.FromArgb(10, 13, 20), Color.FromArgb(238, 242, 250), Color.FromArgb(16, 20, 30)),
                "DARK" => (Color.FromArgb(17, 19, 24), Color.FromArgb(25, 28, 34), Color.FromArgb(244, 244, 246), Color.FromArgb(29, 32, 40)),
                "DAY" => (Color.FromArgb(244, 246, 251), Color.FromArgb(233, 238, 247), Color.FromArgb(15, 23, 42), Color.White),
                "FANTASY" => (Color.FromArgb(14, 19, 36), Color.FromArgb(26, 21, 48), Color.FromArgb(254, 249, 195), Color.FromArgb(28, 24, 54)),
                "CYBERPUNK" => (Color.FromArgb(11, 10, 16), Color.FromArgb(21, 16, 38), Color.FromArgb(248, 250, 252), Color.FromArgb(24, 15, 44)),
                "WARHAMMER 40K" => (Color.FromArgb(12, 10, 8), Color.FromArgb(25, 20, 16), Color.FromArgb(254, 243, 199), Color.FromArgb(33, 26, 22)),
                "ELEMENTAL" => (Color.FromArgb(9, 19, 24), Color.FromArgb(16, 32, 40), Color.FromArgb(239, 250, 253), Color.FromArgb(17, 36, 45)),
                "STORM" => (Color.FromArgb(7, 11, 26), Color.FromArgb(16, 25, 54), Color.FromArgb(241, 245, 255), Color.FromArgb(17, 30, 64)),
                _ => (Color.FromArgb(13, 11, 24), Color.FromArgb(20, 16, 38), Color.FromArgb(248, 250, 252), Color.FromArgb(25, 19, 48))
            };
            this.BackColor = bg;
            headerPanel.BackColor = hdr;
            bodyPanel.BackColor = bg;
            bottomPanel.BackColor = hdr;
            lblTitle.ForeColor = fg; lblModeTitle.ForeColor = fg; lblPathTitle.ForeColor = fg; lblOptionsTitle.ForeColor = fg;
            lblDropHint.ForeColor = isDayTheme ? Color.FromArgb(3, 105, 161) : Color.FromArgb(56, 189, 248);
            lblSubtitle.ForeColor = isDayTheme ? Color.FromArgb(71, 85, 105) : currentAccent;
            txtInstallPath.BackColor = bg;
            txtInstallPath.InputBackColor = inputBg;
            txtInstallPath.IsDayTheme = isDayTheme;
            txtInstallPath.AccentColor = currentAccent;
            txtInstallPath.ForeColor = fg;
            txtInstallPath.Invalidate();
            Color cbBg = isDayTheme ? Color.White : Color.FromArgb(28, 24, 48);
            foreach (var cmb in new[] { cmbLang, cmbTheme, cmbAccent, cmbFont })
            {
                cmb.PopupBackColor = cbBg;
                cmb.PopupTextColor = fg;
                cmb.IsDayTheme = isDayTheme;
                cmb.AccentColor = currentAccent;
                if (!cmb.DroppedDown)
                {
                    cmb.BackColor = cbBg;
                    cmb.ForeColor = fg;
                }
                cmb.RepaintOpenList();
            }

            foreach (var rb in new[] { rbStandard, rbPortable })
            {
                rb.BackColor = bg;
                rb.InputBackColor = inputBg;
                rb.IsDayTheme = isDayTheme;
                rb.AccentColor = currentAccent;
                rb.ForeColor = fg;
                rb.Invalidate();
            }
            foreach (var cb in new[] { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssocPkg })
            {
                cb.BackColor = bg;
                cb.InputBackColor = inputBg;
                cb.IsDayTheme = isDayTheme;
                cb.AccentColor = currentAccent;
                cb.ForeColor = fg;
                cb.Invalidate();
            }
            progressBar.BackColor = bg;
            progressBar.TrackBackColor = inputBg;
            progressBar.IsDayTheme = isDayTheme;
            progressBar.AccentColor = currentAccent;
            progressBar.Invalidate();
            if (isCompleted)
            {
                lblStatus.ForeColor = isDayTheme ? Color.FromArgb(4, 120, 87) : Color.FromArgb(52, 211, 153);
                lblPercent.ForeColor = lblStatus.ForeColor;
            }
            else
            {
                lblStatus.ForeColor = isDayTheme ? Color.FromArgb(15, 23, 42) : Color.FromArgb(226, 232, 240);
                lblPercent.ForeColor = isDayTheme ? Color.FromArgb(71, 85, 105) : currentAccent;
            }

            btnBrowse.BackColor = bg;
            btnCancel.BackColor = hdr;
            btnInstall.BackColor = hdr;
            foreach (var btn in new[] { btnBrowse, btnCancel, btnInstall })
            {
                btn.IsDayTheme = isDayTheme;
                btn.ForeColor = isDayTheme ? Color.FromArgb(15, 23, 42) : Color.White;
                btn.Invalidate();
            }
            if (IsHandleCreated)
            {
                int dark = isDayTheme ? 0 : 1;
                try { DwmSetWindowAttribute(this.Handle, 20, ref dark, sizeof(int)); } catch { }
            }
            headerPanel.Invalidate();
            bodyPanel.Invalidate();
            bottomPanel.Invalidate();
        }

        private void ApplyFont(string fontLabel, bool isPreview = false)
        {
            if (!isPreview) _committedFont = fontLabel;
            var spec = ResolveFontSpec(fontLabel);
            var nextContent = new List<Font>();
            lblTitle.Font = CreateOwnedFont(nextContent, spec, 15.0f, FontStyle.Bold);
            lblSubtitle.Font = CreateOwnedFont(nextContent, spec, 9.0f, FontStyle.Regular);
            var secFont = CreateOwnedFont(nextContent, spec, 9.5f, FontStyle.Bold);
            lblModeTitle.Font = secFont;
            lblPathTitle.Font = secFont;
            lblOptionsTitle.Font = secFont;
            var optFont = CreateOwnedFont(nextContent, spec, 9.1f, FontStyle.Regular);
            rbStandard.Font = optFont;
            rbPortable.Font = optFont;
            foreach (var cb in new[] { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssocPkg })
                cb.Font = optFont;
            txtInstallPath.Font = CreateOwnedFont(nextContent, spec, 9.5f, FontStyle.Regular);
            txtInstallPath.CenterInnerTextBox();
            btnBrowse.Font = CreateOwnedFont(nextContent, spec, 9.3f, FontStyle.Regular);
            lblDropHint.Font = CreateOwnedFont(nextContent, spec, 8.4f, FontStyle.Italic);
            lblStatus.Font = CreateOwnedFont(nextContent, spec, 9.0f, FontStyle.Bold);
            lblPercent.Font = lblStatus.Font;
            btnCancel.Font = CreateOwnedFont(nextContent, spec, 9.5f, FontStyle.Regular);
            btnInstall.Font = CreateOwnedFont(nextContent, spec, 9.8f, FontStyle.Bold);
            var renderF = CreateOwnedFont(nextContent, spec, 8.5f, FontStyle.Regular);
            foreach (var cmb in new[] { cmbLang, cmbTheme, cmbAccent, cmbFont })
                cmb.RenderFont = renderF;

            foreach (var old in _contentFonts) old.Dispose();
            _contentFonts.Clear();
            _contentFonts.AddRange(nextContent);

            bool anyDropped = cmbLang.DroppedDown || cmbTheme.DroppedDown || cmbAccent.DroppedDown || cmbFont.DroppedDown;
            if (!isPreview && !anyDropped)
            {
                var nextChrome = new List<Font>();
                this.Font = CreateOwnedFont(nextChrome, spec, 9.3f, FontStyle.Regular);
                var cmbF = CreateOwnedFont(nextChrome, spec, 8.5f, FontStyle.Regular);
                cmbLang.Font = cmbF;
                cmbTheme.Font = cmbF;
                cmbAccent.Font = cmbF;
                cmbFont.Font = cmbF;
                foreach (var old in _chromeFonts) old.Dispose();
                _chromeFonts.Clear();
                _chromeFonts.AddRange(nextChrome);
            }

            foreach (var cmb in new[] { cmbLang, cmbTheme, cmbAccent, cmbFont })
                cmb.RepaintOpenList();
            headerPanel.Invalidate(true);
            bodyPanel.Invalidate(true);
            bottomPanel.Invalidate(true);
        }

        private void ApplyAccent(int index, bool isPreview = false)
        {
            int clamped = Math.Clamp(index, 0, AccentPalette.Length - 1);
            if (!isPreview) _committedAccentIndex = clamped;
            currentAccent = AccentPalette[clamped];
            var grad = AccentButtonGradients[clamped];
            btnInstall.PrimaryColor = currentAccent;
            btnInstall.PrimaryButtonTop = grad.Top;
            btnInstall.PrimaryButtonBot = grad.Bot;
            btnBrowse.PrimaryColor = currentAccent;
            btnCancel.PrimaryColor = currentAccent;
            txtInstallPath.AccentColor = currentAccent;
            txtInstallPath.Invalidate();
            progressBar.AccentColor = currentAccent;
            progressBar.Invalidate();
            if (!isDayTheme)
            {
                lblSubtitle.ForeColor = currentAccent;
                if (!isCompleted) lblPercent.ForeColor = currentAccent;
            }
            foreach (var rb in new[] { rbStandard, rbPortable })
            {
                rb.AccentColor = currentAccent;
                rb.Invalidate();
            }
            foreach (var cb in new[] { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssocPkg })
            {
                cb.AccentColor = currentAccent;
                cb.Invalidate();
            }
            foreach (var cmb in new[] { cmbLang, cmbTheme, cmbAccent, cmbFont })
            {
                cmb.AccentColor = currentAccent;
                cmb.RepaintOpenList();
            }
            headerPanel.Invalidate(); btnInstall.Invalidate();
        }

        private void Mode_CheckedChanged(object? sender, EventArgs e)
        {
            if (isInstalling) return;
            if (rbPortable.Checked)
            {
                // Clean path without PORTABLE or version suffix (Law #44)
                txtInstallPath.Text = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, AppFolderName);
                chkDesktop.Checked = false;
                chkStartMenu.Checked = false;
                chkAssocPkg.Checked = false;
            }
            else
            {
                txtInstallPath.Text = GetDefaultStandardPath(detectedInstallLocation);
                chkDesktop.Checked = true;
                chkStartMenu.Checked = true;
                chkAssocPkg.Checked = true;
            }
        }

        private void BtnBrowse_Click(object? sender, EventArgs e)
        {
            if (isInstalling) return;
            using var fbd = new FolderBrowserDialog { Description = AppDisplayName, UseDescriptionForTitle = true };
            if (fbd.ShowDialog() == DialogResult.OK)
                txtInstallPath.Text = Path.Combine(fbd.SelectedPath, AppFolderName);
        }

        private CancellationTokenSource? _installCts;

        private async void BtnInstall_Click(object? sender, EventArgs e)
        {
            if (isCompleted)
            {
                this.Close();
                return;
            }
            if (isInstalling) return;
            isInstalling = true;
            _installCts?.Dispose();
            _installCts = new CancellationTokenSource();
            var ct = _installCts.Token;
            btnInstall.Enabled = false;
            btnCancel.Enabled = true;
            progressBar.ResetInstant(0);
            progressBar.Visible = true;
            lblPercent.Text = "0%";
            lblPercent.ForeColor = isDayTheme ? Color.FromArgb(71, 85, 105) : currentAccent;
            lblPercent.Visible = true;
            lblStatus.Visible = true;
            lblStatus.ForeColor = isDayTheme ? Color.FromArgb(15, 23, 42) : Color.FromArgb(226, 232, 240);

            try
            {
                string targetDir = txtInstallPath.Text.Trim();
                if (string.IsNullOrEmpty(targetDir)) targetDir = GetDefaultStandardPath(detectedInstallLocation);
                bool portable = rbPortable.Checked;

                lblStatus.Text = currentPack.StepStop;
                progressBar.Value = 10;
                await Task.Delay(60, ct);

                var opts = new InstallOptions(
                    targetDir,
                    portable,
                    chkDesktop.Checked,
                    chkStartMenu.Checked,
                    chkFirewall.Checked,
                    chkInstallCert.Checked,
                    chkLongPaths.Checked,
                    chkAssocPkg.Checked);

                await Task.Run(() => PerformInstall(opts, (pct, stepKey) =>
                {
                    if (!IsDisposed)
                    {
                        this.Invoke(new Action(() =>
                        {
                            progressBar.Value = Math.Clamp(pct, 0, 100);
                            lblStatus.Text = stepKey switch
                            {
                                "cert" => currentPack.StepCert,
                                "extract" => currentPack.StepExtract,
                                "integrate" => currentPack.StepIntegrate,
                                "firewall" => currentPack.StepFirewall,
                                _ => currentPack.StepStop
                            };
                        }));
                    }
                }, ct), ct);

                string targetExe = Path.Combine(targetDir, ExeName);
                SaveEcosystemProfileNonClobbering();
                progressBar.IsCompleted = true;
                await progressBar.WaitForSmoothReachAsync(100, 360);
                lblPercent.Text = "100%";
                lblPercent.ForeColor = isDayTheme ? Color.FromArgb(4, 120, 87) : Color.FromArgb(52, 211, 153);
                lblStatus.ForeColor = lblPercent.ForeColor;
                lblStatus.Text = currentPack.StepDone;
                isCompleted = true;
                btnInstall.Text = currentPack.DoneBtn;
                btnCancel.Text = currentPack.CloseBtn;
                btnInstall.Enabled = false;
                btnCancel.Enabled = false;
                btnInstall.Invalidate();
                btnCancel.Invalidate();
                if (chkRunAfter.Checked && File.Exists(targetExe))
                {
                    Process.Start(new ProcessStartInfo { FileName = targetExe, WorkingDirectory = targetDir, UseShellExecute = true });
                }
                await Task.Delay(350);
                this.Close();
            }
            catch (OperationCanceledException)
            {
                lblStatus.ForeColor = isDayTheme ? Color.FromArgb(190, 18, 60) : Color.FromArgb(244, 63, 94);
                lblStatus.Text = currentPack.Cancel;
                btnInstall.Enabled = true;
                btnCancel.Enabled = true;
                isInstalling = false;
            }
            catch (Exception ex)
            {
                lblStatus.ForeColor = isDayTheme ? Color.FromArgb(190, 18, 60) : Color.FromArgb(244, 63, 94);
                lblStatus.Text = currentPack.ErrPrefix + ex.Message;
                btnInstall.Enabled = true;
                btnCancel.Enabled = true;
                isInstalling = false;
            }
        }

        internal sealed record InstallOptions(
            string TargetDir,
            bool Portable,
            bool DesktopShortcut,
            bool StartMenuShortcut,
            bool FirewallRules,
            bool InstallCert,
            bool EnableLongPaths = true,
            bool AssocPkg = true);

        internal static void PerformInstall(InstallOptions opts, Action<int, string>? onProgress = null, CancellationToken ct = default)
        {
            ct.ThrowIfCancellationRequested();
            Directory.CreateDirectory(opts.TargetDir);
            onProgress?.Invoke(10, "stop");

            foreach (var pName in new[] { "STORM PS4 PKG SENDER", "storm_ps4_pkg_sender" })
            {
                foreach (var p in Process.GetProcessesByName(pName))
                {
                    try { p.Kill(); p.WaitForExit(1500); } catch { }
                }
            }

            string targetExe = Path.Combine(opts.TargetDir, ExeName);
            string targetCer = Path.Combine(opts.TargetDir, "STORM_SERTIFICATE.cer");

            if (opts.InstallCert)
            {
                onProgress?.Invoke(25, "cert");
                ExtractResource("STORM_SERTIFICATE.cer", targetCer);
                if (File.Exists(targetCer))
                {
                    try
                    {
                        using var cert = X509CertificateLoader.LoadCertificateFromFile(targetCer);
                        using var store = new X509Store(StoreName.Root, StoreLocation.LocalMachine);
                        store.Open(OpenFlags.ReadWrite);
                        store.Add(cert);
                    }
                    catch { }
                }
            }

            onProgress?.Invoke(40, "extract");
            var asm = Assembly.GetExecutingAssembly();
            string root = Path.GetFullPath(opts.TargetDir).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) + Path.DirectorySeparatorChar;
            foreach (var name in asm.GetManifestResourceNames())
            {
                if (!name.EndsWith("Payload.zip", StringComparison.OrdinalIgnoreCase)) continue;
                using var s = asm.GetManifestResourceStream(name);
                if (s == null) continue;
                using var zip = new ZipArchive(s, ZipArchiveMode.Read);
                int total = Math.Max(1, zip.Entries.Count);
                int done = 0;
                foreach (var entry in zip.Entries)
                {
                    ct.ThrowIfCancellationRequested();
                    string outPath = Path.GetFullPath(Path.Combine(opts.TargetDir, entry.FullName.Replace('/', Path.DirectorySeparatorChar)));
                    if (!outPath.StartsWith(root, StringComparison.OrdinalIgnoreCase)) continue;
                    if (string.IsNullOrEmpty(entry.Name)) { Directory.CreateDirectory(outPath); continue; }
                    string? dir = Path.GetDirectoryName(outPath);
                    if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                    try { entry.ExtractToFile(outPath, overwrite: true); }
                    catch (IOException)
                    {
                        try { File.Move(outPath, outPath + ".old_storm", overwrite: true); entry.ExtractToFile(outPath, overwrite: true); } catch { }
                    }
                    done++;
                    onProgress?.Invoke(40 + (int)((float)done / total * 45), "extract");
                }
            }

            string targetIco = Path.Combine(opts.TargetDir, "AppIcon.ico");
            if (!File.Exists(targetIco)) targetIco = Path.Combine(opts.TargetDir, "assets", "AppIcon.ico");

            if (opts.Portable)
            {
                File.WriteAllText(Path.Combine(opts.TargetDir, ".portable"), "STORM PS4 PKG SENDER\n");
                Directory.CreateDirectory(Path.Combine(opts.TargetDir, "data"));
            }
            try { DeleteFileW(targetExe + ":Zone.Identifier"); } catch { }

            onProgress?.Invoke(90, "integrate");
            if (opts.DesktopShortcut)
            {
                string desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                CreateShortcut(Path.Combine(desktop, $"{AppDisplayName}.lnk"), targetExe, targetIco, AppDisplayName);
            }
            if (opts.StartMenuShortcut)
            {
                string programs = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
                string startDir = Path.Combine(programs, AppFolderName);
                Directory.CreateDirectory(startDir);
                CreateShortcut(Path.Combine(startDir, $"{AppDisplayName}.lnk"), targetExe, targetIco, AppDisplayName);
            }
            if (!opts.Portable)
            {
                string uninstExe = Path.Combine(opts.TargetDir, UninstallExeName);
                try
                {
                    string selfExe = Environment.ProcessPath ?? "";
                    if (!string.IsNullOrEmpty(selfExe) && File.Exists(selfExe) &&
                        !Path.GetFullPath(selfExe).Equals(Path.GetFullPath(uninstExe), StringComparison.OrdinalIgnoreCase))
                    {
                        File.Copy(selfExe, uninstExe, overwrite: true);
                    }
                }
                catch { }

                try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM_PS4_PKG_SENDER", throwOnMissingSubKey: false); } catch { }
                try
                {
                    string legacyExe = Path.Combine(opts.TargetDir, "storm_ps4_pkg_sender.exe");
                    if (File.Exists(legacyExe)) File.Delete(legacyExe);
                }
                catch { }
                try
                {
                    string legacyStartLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), $"{AppDisplayName}.lnk");
                    if (File.Exists(legacyStartLnk)) File.Delete(legacyStartLnk);
                }
                catch { }
                using var key = Registry.CurrentUser.CreateSubKey(UninstallSubKey);
                key?.SetValue("DisplayName", AppDisplayName);
                key?.SetValue("DisplayVersion", AppVersion);
                key?.SetValue("Publisher", "STORM TEAM");
                key?.SetValue("DisplayIcon", File.Exists(targetIco) ? $"{targetIco},0" : $"{targetExe},0");
                key?.SetValue("InstallLocation", opts.TargetDir);
                key?.SetValue("UninstallString", $"\"{uninstExe}\" --uninstall");
            }

            if (opts.EnableLongPaths)
            {
                try
                {
                    using var fsKey = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\FileSystem", writable: true);
                    fsKey?.SetValue("LongPathsEnabled", 1, RegistryValueKind.DWord);
                }
                catch { }
            }

            if (!opts.Portable && opts.AssocPkg)
            {
                try
                {
                    using var extKey = Registry.CurrentUser.CreateSubKey(@"Software\Classes\.pkg");
                    extKey?.SetValue("", "STORM.PS4.PKG");
                    using var progKey = Registry.CurrentUser.CreateSubKey(@"Software\Classes\STORM.PS4.PKG");
                    progKey?.SetValue("", "PlayStation 4 Package (PKG)");
                    using var iconKey = progKey?.CreateSubKey("DefaultIcon");
                    iconKey?.SetValue("", File.Exists(targetIco) ? $"{targetIco},0" : $"{targetExe},0");
                    using var cmdKey = progKey?.CreateSubKey(@"shell\open\command");
                    cmdKey?.SetValue("", $"\"{targetExe}\" \"%1\"");
                }
                catch { }
            }

            if (opts.FirewallRules)
            {
                onProgress?.Invoke(95, "firewall");
                AddFirewallRules(targetExe, AppDisplayName);
            }

            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, IntPtr.Zero, IntPtr.Zero);
        }

        internal static void PerformUninstall(string installDir, bool silent)
        {
            var lp = FindPack(DetectOsLanguageCode());
            foreach (var pName in new[] { "STORM PS4 PKG SENDER", "storm_ps4_pkg_sender" })
            {
                foreach (var p in Process.GetProcessesByName(pName))
                {
                    try { p.Kill(); p.WaitForExit(1500); } catch { }
                }
            }

            RemoveFirewallRules(AppDisplayName);
            try
            {
                string desktopLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), $"{AppDisplayName}.lnk");
                if (File.Exists(desktopLnk)) File.Delete(desktopLnk);
            }
            catch { }
            try
            {
                string startDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), AppFolderName);
                if (Directory.Exists(startDir)) Directory.Delete(startDir, recursive: true);
            }
            catch { }
            try
            {
                Registry.CurrentUser.DeleteSubKeyTree(UninstallSubKey, throwOnMissingSubKey: false);
            }
            catch { }
            try
            {
                Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM_PS4_PKG_SENDER", throwOnMissingSubKey: false);
            }
            catch { }
            try
            {
                using var extKey = Registry.CurrentUser.OpenSubKey(@"Software\Classes\.pkg", writable: true);
                if (string.Equals(extKey?.GetValue("") as string, "STORM.PS4.PKG", StringComparison.OrdinalIgnoreCase))
                {
                    extKey?.DeleteValue("", throwOnMissingValue: false);
                }
                Registry.CurrentUser.DeleteSubKeyTree(@"Software\Classes\STORM.PS4.PKG", throwOnMissingSubKey: false);
            }
            catch { }

            if (!string.IsNullOrWhiteSpace(installDir) && Directory.Exists(installDir))
            {
                string full = Path.GetFullPath(installDir);
                // Safe self-cleanup using ArgumentList (zero shell command injection)
                string psScript = $"Start-Sleep -Milliseconds 900; Remove-Item -LiteralPath '{full.Replace("'", "''")}' -Recurse -Force -ErrorAction SilentlyContinue";
                var psi = new ProcessStartInfo
                {
                    FileName = "powershell.exe",
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    WindowStyle = ProcessWindowStyle.Hidden
                };
                psi.ArgumentList.Add("-NoProfile");
                psi.ArgumentList.Add("-WindowStyle");
                psi.ArgumentList.Add("Hidden");
                psi.ArgumentList.Add("-Command");
                psi.ArgumentList.Add(psScript);
                try { Process.Start(psi); } catch { }
            }

            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, IntPtr.Zero, IntPtr.Zero);
            if (!silent)
            {
                MessageBox.Show(lp.UninstDone, lp.UninstTitle, MessageBoxButtons.OK, MessageBoxIcon.Information);
            }
        }

        private static void RunNetshArgs(params string[] args)
        {
            try
            {
                var psi = new ProcessStartInfo { FileName = "netsh", UseShellExecute = false, CreateNoWindow = true };
                foreach (var a in args) psi.ArgumentList.Add(a);
                using var p = Process.Start(psi);
                p?.WaitForExit(4000);
            }
            catch { }
        }

        private static void AddFirewallRules(string exePath, string name)
        {
            RemoveFirewallRules(name);
            foreach (var dir in new[] { "in", "out" })
            {
                RunNetshArgs("advfirewall", "firewall", "add", "rule", $"name={name} ({dir})", $"dir={dir}", "action=allow", $"program={exePath}", "enable=yes");
            }
            RunNetshArgs("advfirewall", "firewall", "add", "rule", $"name={name} HTTP", "dir=in", "action=allow", "protocol=TCP", "localport=8899,12800-12820", "enable=yes");
            RunNetshArgs("advfirewall", "firewall", "add", "rule", $"name={name} UDP Discovery (in)", "dir=in", "action=allow", "protocol=UDP", "localport=12814", "enable=yes");
            RunNetshArgs("advfirewall", "firewall", "add", "rule", $"name={name} UDP Discovery (out)", "dir=out", "action=allow", "protocol=UDP", "remoteport=12814", "enable=yes");
        }

        private static void RemoveFirewallRules(string name)
        {
            RunNetshArgs("advfirewall", "firewall", "delete", "rule", $"name={name} (in)");
            RunNetshArgs("advfirewall", "firewall", "delete", "rule", $"name={name} (out)");
            RunNetshArgs("advfirewall", "firewall", "delete", "rule", $"name={name} HTTP");
            RunNetshArgs("advfirewall", "firewall", "delete", "rule", $"name={name} UDP Discovery (in)");
            RunNetshArgs("advfirewall", "firewall", "delete", "rule", $"name={name} UDP Discovery (out)");
        }

        private static void ExtractResource(string resName, string targetPath)
        {
            try
            {
                var asm = Assembly.GetExecutingAssembly();
                foreach (var n in asm.GetManifestResourceNames())
                {
                    if (n.EndsWith(resName, StringComparison.OrdinalIgnoreCase))
                    {
                        using var s = asm.GetManifestResourceStream(n);
                        if (s != null)
                        {
                            using var fs = File.Create(targetPath);
                            s.CopyTo(fs);
                        }
                        return;
                    }
                }
            }
            catch { }
        }

        private static void CreateShortcut(string lnkPath, string targetExe, string iconPath, string desc)
        {
            try
            {
                Type? shellType = Type.GetTypeFromProgID("WScript.Shell");
                if (shellType == null) return;
                dynamic shell = Activator.CreateInstance(shellType)!;
                dynamic sc = shell.CreateShortcut(lnkPath);
                sc.TargetPath = targetExe;
                sc.WorkingDirectory = Path.GetDirectoryName(targetExe) ?? "";
                sc.IconLocation = File.Exists(iconPath) ? $"{iconPath},0" : $"{targetExe},0";
                sc.Description = desc;
                sc.Save();
            }
            catch { }
        }
    }

    internal static class Program
    {
        [STAThread]
        private static void Main(string[] args)
        {
            using var singleMutex = new Mutex(true, "Local\\STORM_PS4_PKG_SENDER_InstallerMutex", out bool createdNew);
            if (!createdNew)
            {
                return;
            }

            bool uninstall = false;
            bool silent = false;
            foreach (var a in args)
            {
                if (a.Equals("--uninstall", StringComparison.OrdinalIgnoreCase) || a.Equals("/uninstall", StringComparison.OrdinalIgnoreCase))
                    uninstall = true;
                else if (a.Equals("/S", StringComparison.OrdinalIgnoreCase) || a.Equals("--silent", StringComparison.OrdinalIgnoreCase))
                    silent = true;
            }

            if (uninstall)
            {
                string dir = "";
                try
                {
                    using var k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM PS4 PKG SENDER");
                    dir = k?.GetValue("InstallLocation") as string ?? "";
                }
                catch { }
                if (string.IsNullOrWhiteSpace(dir)) dir = AppDomain.CurrentDomain.BaseDirectory;
                InstallerForm.PerformUninstall(dir, silent);
                return;
            }

            bool autoRun = false;
            foreach (var a in args)
            {
                if (a.Equals("--auto", StringComparison.OrdinalIgnoreCase) || a.Equals("/auto", StringComparison.OrdinalIgnoreCase))
                    autoRun = true;
            }
            if (silent || autoRun)
            {
                string target = InstallerForm.GetDefaultStandardPath(null);
                InstallerForm.PerformInstall(new InstallerForm.InstallOptions(target, false, true, true, true, true, true, true));
                if (autoRun)
                {
                    string exePath = Path.Combine(target, "STORM PS4 PKG SENDER.exe");
                    if (File.Exists(exePath))
                    {
                        try { Process.Start(new ProcessStartInfo { FileName = exePath, WorkingDirectory = target, UseShellExecute = true }); } catch { }
                    }
                }
                return;
            }

            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.Run(new InstallerForm());
        }
    }
}
