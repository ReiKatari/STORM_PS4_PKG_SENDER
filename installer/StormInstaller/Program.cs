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
            if (Width <= 2 || Height <= 2) return;
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(10, 9, 28)));

            int offset = _pressed ? 2 : (_hover ? -1 : 0);
            Rectangle rect = new Rectangle(1, 2 + Math.Max(0, offset), Width - 3, Height - 5);
            using var path = InstallerForm.GetRoundedRectPath(rect, 6);

            if (!_pressed)
            {
                Rectangle shadowRect = new Rectangle(1, 4, Width - 3, Height - 5);
                using var shadowPath = InstallerForm.GetRoundedRectPath(shadowRect, 6);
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
            using (var topPen = new Pen(borderCol, 1.1f))
            {
                g.DrawPath(topPen, path);
            }
            // STORM PRISM top glass bevel highlight
            using (var bevelPen = new Pen(Color.FromArgb(IsDayTheme ? 150 : 48, 255, 255, 255), 1f))
            {
                g.DrawLine(bevelPen, rect.X + 6, rect.Y + 1, rect.Right - 6, rect.Y + 1);
            }

            var flags = TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix;
            if (RightToLeft == RightToLeft.Yes) flags |= TextFormatFlags.RightToLeft;
            TextRenderer.DrawText(g, Text, Font, rect, Enabled ? textFg : Color.FromArgb(148, 163, 184), flags);
        }
    }

    public sealed class StormCheckBox : CheckBox
    {
        public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
        public Color InputBackColor { get; set; } = Color.FromArgb(24, 22, 62);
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
            if (Width <= 2 || Height <= 2) return;
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(10, 9, 28)));

            int boxSize = 16;
            int by = (Height - boxSize) / 2;
            bool rtl = RightToLeft == RightToLeft.Yes;
            var boxRect = rtl ? new Rectangle(Width - boxSize - 2, by, boxSize, boxSize) : new Rectangle(1, by, boxSize, boxSize);
            using var boxPath = InstallerForm.GetRoundedRectPath(boxRect, 4);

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

            int textW = Math.Max(10, Width - boxSize - 14);
            int textX = rtl ? 2 : boxSize + 10;
            var baseFlags = TextFormatFlags.NoPrefix | TextFormatFlags.WordBreak |
                            (rtl ? (TextFormatFlags.Right | TextFormatFlags.RightToLeft) : TextFormatFlags.Left);
            var measured = TextRenderer.MeasureText(g, Text, Font, new Size(textW, Height + 20), baseFlags);
            var singleLineH = TextRenderer.MeasureText(g, "Ag", Font, new Size(textW, Height + 20), TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine).Height;
            if (measured.Height <= singleLineH + 4)
            {
                var singleRect = new Rectangle(textX, 0, textW, Height);
                var singleFlags = TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix |
                                  (rtl ? (TextFormatFlags.Right | TextFormatFlags.RightToLeft) : TextFormatFlags.Left);
                TextRenderer.DrawText(g, Text, Font, singleRect, ForeColor, singleFlags);
            }
            else
            {
                int ty = Math.Max(0, (Height - measured.Height) / 2);
                var wrapRect = new Rectangle(textX, ty, textW, Height - ty);
                TextRenderer.DrawText(g, Text, Font, wrapRect, ForeColor, baseFlags);
            }
        }
    }

    public sealed class StormRadioButton : RadioButton
    {
        public Color AccentColor { get; set; } = Color.FromArgb(139, 92, 246);
        public Color InputBackColor { get; set; } = Color.FromArgb(24, 22, 62);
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
            if (Width <= 2 || Height <= 2) return;
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(10, 9, 28)));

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
        private Color _inputBackColor = Color.FromArgb(24, 22, 62);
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
            if (Width <= 2 || Height <= 2) return;
            var g = pevent.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(InstallerForm.ResolveOpaqueBackColor(Parent, IsDayTheme ? Color.FromArgb(241, 245, 249) : Color.FromArgb(10, 9, 28)));

            Rectangle rect = new Rectangle(1, 2, Width - 3, Height - 5);
            using var path = InstallerForm.GetRoundedRectPath(rect, 6);

            Rectangle shadowRect = new Rectangle(1, 4, Width - 3, Height - 5);
            using (var shadowPath = InstallerForm.GetRoundedRectPath(shadowRect, 6))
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
                using var glowPen = new Pen(Color.FromArgb(65, AccentColor), 2.4f);
                g.DrawPath(glowPen, path);
                using var borderPen = new Pen(AccentColor, 1.4f);
                g.DrawPath(borderPen, path);
            }
            else if (_hover)
            {
                using var borderPen = new Pen(Color.FromArgb(185, AccentColor), 1.3f);
                g.DrawPath(borderPen, path);
            }
            else
            {
                Color borderCol = IsDayTheme ? Color.FromArgb(148, 163, 184) : Color.FromArgb(88, 76, 134);
                using var borderPen = new Pen(borderCol, 1.2f);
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
        private Color _trackBackColor = Color.FromArgb(24, 22, 62);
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

        public Color PopupBackColor { get; set; } = Color.FromArgb(24, 22, 62);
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
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:EmbeddedFonts] {ex.Message}"); }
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

    internal sealed class StormBufferedPanel : Panel
    {
        public StormBufferedPanel()
        {
            SetStyle(
                ControlStyles.AllPaintingInWmPaint
                | ControlStyles.OptimizedDoubleBuffer
                | ControlStyles.UserPaint
                | ControlStyles.ResizeRedraw,
                true);
            DoubleBuffered = true;
            UpdateStyles();
        }
    }

    public sealed class InstallerForm : Form
    {
        private const string AppDisplayName = "STORM PS4 PKG SENDER";
        private const string AppVersion = "2.8.0";
        private const string AppFolderName = "STORM PS4 PKG SENDER";
        private const string ExeName = "STORM PS4 PKG SENDER.exe";
        private const string UninstallExeName = "Uninstall.exe";
        private const string UninstallSubKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM PS4 PKG SENDER";
        private const string LegacyUninstallSubKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM_PS4_PKG_SENDER";
        private const string StormAppRegSubKey = @"Software\STORM\Apps\STORM_PS4_PKG_SENDER";

        private static readonly LangPack[] Languages = BuildLanguages();

        private bool _headerRtl = false;
        private StormBufferedPanel headerPanel = null!;
        private StormBufferedPanel bodyPanel = null!;
        private StormBufferedPanel bottomPanel = null!;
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
        private readonly List<Font> _footerFonts = new();
        private readonly Dictionary<int, Font> _dropdownFontCache = new();
        private int _committedLangIndex = 1;
        private const int OpticalDotGridStepPx = 22;
        private string _committedTheme = "STORM MIDNIGHT";
        private int _committedAccentIndex = 0;
        private string _committedFont = "Century Gothic";
        private bool _userChangedAppearance = false;

        private StormProgressBar progressBar = null!;
        private Label lblStatus = null!;
        private Label lblPercent = null!;
        private Label lblPrismFooter = null!;
        private VolumetricButton btnCancel = null!;
        private VolumetricButton btnInstall = null!;

        private Bitmap? _headerLogoBitmap;
        private Bitmap? _dotTileBmp;
        private TextureBrush? _dotTileBrush;
        private bool _dotTileIsDay = false;
        private System.Windows.Forms.Timer? _fadeTimer;
        private Stopwatch? _fadeWatch;
        private bool isInstalling = false;
        private bool isCompleted = false;
        private bool isDayTheme = false;
        private Color currentAccent = Color.FromArgb(139, 92, 246);
        private LangPack currentPack = Languages[1]; // en fallback
        private string? detectedInstallLocation;

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern int SetCurrentProcessExplicitAppUserModelID(string appID);

        [DllImport("dwmapi.dll", PreserveSig = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

        [DllImport("ole32.dll")]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern int RevokeDragDrop(IntPtr hwnd);

        [DllImport("shell32.dll")]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern void DragAcceptFiles(IntPtr hwnd, bool fAccept);

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern uint DragQueryFile(IntPtr hDrop, uint iFile, System.Text.StringBuilder? lpszFile, int cch);

        [DllImport("shell32.dll")]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern void DragFinish(IntPtr hDrop);

        [DllImport("user32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern bool ChangeWindowMessageFilterEx(IntPtr hWnd, uint message, uint action, IntPtr pChangeFilterStruct);

        [DllImport("user32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern bool ChangeWindowMessageFilter(uint message, uint action);

        [DllImport("shell32.dll")]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern void SHChangeNotify(int wEventId, int uFlags, IntPtr dwItem1, IntPtr dwItem2);

        [DllImport("shell32.dll", EntryPoint = "SHChangeNotify", CharSet = CharSet.Unicode)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern void SHChangeNotifyPath(int wEventId, int uFlags, string? dwItem1, IntPtr dwItem2);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool DeleteFileW(string name);

        [DllImport("user32.dll")]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern IntPtr GetShellWindow();

        [DllImport("user32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

        [DllImport("kernel32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern IntPtr GetCurrentProcess();

        [DllImport("kernel32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        private static extern IntPtr OpenProcess(uint dwDesiredAccess, bool bInheritHandle, uint dwProcessId);

        [DllImport("kernel32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool CloseHandle(IntPtr hObject);

        [DllImport("advapi32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool OpenProcessToken(IntPtr ProcessHandle, uint DesiredAccess, out IntPtr TokenHandle);

        [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool LookupPrivilegeValueW(string? lpSystemName, string lpName, out LUID lpLuid);

        [DllImport("advapi32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool AdjustTokenPrivileges(
            IntPtr TokenHandle, bool DisableAllPrivileges, ref TOKEN_PRIVILEGES NewState,
            uint BufferLength, IntPtr PreviousState, IntPtr ReturnLength);

        [DllImport("advapi32.dll", SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool DuplicateTokenEx(
            IntPtr hExistingToken, uint dwDesiredAccess, IntPtr lpTokenAttributes,
            int ImpersonationLevel, int TokenType, out IntPtr phNewToken);

        [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool CreateProcessWithTokenW(
            IntPtr hToken, uint dwLogonFlags, string? lpApplicationName, string? lpCommandLine,
            uint dwCreationFlags, IntPtr lpEnvironment, string? lpCurrentDirectory,
            ref STARTUPINFO lpStartupInfo, out PROCESS_INFORMATION lpProcessInformation);

        [StructLayout(LayoutKind.Sequential)]
        private struct LUID { public uint LowPart; public int HighPart; }

        [StructLayout(LayoutKind.Sequential)]
        private struct TOKEN_PRIVILEGES
        {
            public uint PrivilegeCount;
            public LUID Luid;
            public uint Attributes;
        }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct STARTUPINFO
        {
            public int cb;
            public string? lpReserved;
            public string? lpDesktop;
            public string? lpTitle;
            public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
            public short wShowWindow, cbReserved2;
            public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct PROCESS_INFORMATION
        {
            public IntPtr hProcess, hThread;
            public uint dwProcessId, dwThreadId;
        }

        /// <summary>
        /// Law 71 (G-UNIVERSAL-DRAG-DROP): Launch the installed application de-elevated
        /// (Medium Integrity via Explorer shell token) so OLE Drag-and-Drop and WebView2 work without UIPI block.
        /// </summary>
        internal static void LaunchAppDeElevated(string exePath, string workingDir)
        {
            if (string.IsNullOrWhiteSpace(exePath) || !File.Exists(exePath)) return;
            IntPtr hCurToken = IntPtr.Zero;
            IntPtr hShellProc = IntPtr.Zero;
            IntPtr hShellToken = IntPtr.Zero;
            IntPtr hPrimaryToken = IntPtr.Zero;
            try
            {
                const uint TOKEN_ADJUST_PRIVILEGES = 0x0020;
                const uint TOKEN_QUERY = 0x0008;
                const uint TOKEN_DUPLICATE = 0x0002;
                const uint TOKEN_ASSIGN_PRIMARY = 0x0001;
                const uint TOKEN_ADJUST_DEFAULT = 0x0080;
                const uint TOKEN_ADJUST_SESSIONID = 0x0100;
                const uint PROCESS_QUERY_INFORMATION = 0x0400;
                const uint SE_PRIVILEGE_ENABLED = 0x00000002;
                const uint LOGON_WITH_PROFILE = 0x00000001;

                if (OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, out hCurToken))
                {
                    if (LookupPrivilegeValueW(null, "SeIncreaseQuotaPrivilege", out var luid))
                    {
                        var tp = new TOKEN_PRIVILEGES { PrivilegeCount = 1, Luid = luid, Attributes = SE_PRIVILEGE_ENABLED };
                        AdjustTokenPrivileges(hCurToken, false, ref tp, 0, IntPtr.Zero, IntPtr.Zero);
                    }
                }
                IntPtr shellWnd = GetShellWindow();
                if (shellWnd != IntPtr.Zero)
                {
                    GetWindowThreadProcessId(shellWnd, out uint shellPid);
                    if (shellPid != 0)
                    {
                        hShellProc = OpenProcess(PROCESS_QUERY_INFORMATION, false, shellPid);
                        if (hShellProc != IntPtr.Zero && OpenProcessToken(hShellProc, TOKEN_DUPLICATE | TOKEN_QUERY, out hShellToken))
                        {
                            uint desiredAccess = TOKEN_ASSIGN_PRIMARY | TOKEN_DUPLICATE | TOKEN_QUERY
                                               | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID;
                            if (DuplicateTokenEx(hShellToken, desiredAccess, IntPtr.Zero, 2, 1, out hPrimaryToken))
                            {
                                var si = new STARTUPINFO { cb = Marshal.SizeOf<STARTUPINFO>() };
                                if (CreateProcessWithTokenW(
                                        hPrimaryToken, LOGON_WITH_PROFILE, exePath, $"\"{exePath}\"", 0,
                                        IntPtr.Zero, string.IsNullOrWhiteSpace(workingDir) ? Path.GetDirectoryName(exePath) : workingDir,
                                        ref si, out var pi))
                                {
                                    if (pi.hThread != IntPtr.Zero) CloseHandle(pi.hThread);
                                    if (pi.hProcess != IntPtr.Zero) CloseHandle(pi.hProcess);
                                    return;
                                }
                            }
                        }
                    }
                }
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:LaunchDeElevatedToken] {ex.Message}"); }
            finally
            {
                if (hPrimaryToken != IntPtr.Zero) CloseHandle(hPrimaryToken);
                if (hShellToken != IntPtr.Zero) CloseHandle(hShellToken);
                if (hShellProc != IntPtr.Zero) CloseHandle(hShellProc);
                if (hCurToken != IntPtr.Zero) CloseHandle(hCurToken);
            }
            try
            {
                Process.Start(new ProcessStartInfo
                {
                    FileName = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe"),
                    Arguments = $"\"{exePath}\"",
                    UseShellExecute = true
                });
                return;
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:LaunchExplorer] {ex.Message}"); }
            try
            {
                Process.Start(new ProcessStartInfo { FileName = exePath, WorkingDirectory = workingDir, UseShellExecute = true });
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:LaunchFallback] {ex.Message}"); }
        }

        private const uint MSGFLT_ALLOW = 1;
        private const uint WM_DROPFILES = 0x0233;
        private const uint WM_COPYDATA = 0x004A;
        private const uint WM_COPYGLOBALDATA = 0x0049;
        private const int SHCNE_UPDATEITEM = 0x00002000;
        private const int SHCNE_ASSOCCHANGED = 0x08000000;
        private const int SHCNF_IDLIST = 0x0000;
        private const int SHCNF_PATHW = 0x0005;
        private const int SHCNF_FLUSHNOWAIT = 0x2000;
        private const int DWMWA_USE_IMMERSIVE_DARK_MODE = 20;
        private const int DWMWA_WINDOW_CORNER_PREFERENCE = 33;
        private const int DWMWA_CAPTION_COLOR = 35;
        private const int DWMWCP_ROUND = 2;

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
                "Zertifikat STORM CERTIFICATE (SIGNATURE) registrieren",
                $"{AppDisplayName} nach der Installation starten",
                "Lange Dateipfade aktivieren (Windows LongPathsEnabled)",
                ".pkg-Dateien mit STORM PS4 PKG SENDER verknüpfen",
                "Abbrechen", "Schließen", "Installieren", "Fertig",
                "Laufende Prozesse werden beendet...",
                "Zertifikat STORM CERTIFICATE (SIGNATURE) wird registriert...",
                $"Dateien von {AppDisplayName} werden entpackt...",
                "Verknüpfungen und Windows-Registrierung werden erstellt...",
                "Windows-Firewall-Regeln werden eingerichtet...",
                $"{AppDisplayName} wurde erfolgreich installiert!",
                "Fehler: ",
                $"{AppDisplayName} wurde erfolgreich deinstalliert.",
                $"{AppDisplayName} - Deinstallation"),

            new LangPack("en", "English", false,
                $"Setup wizard - {AppVersion}",
                "Installation mode:",
                $"Standard installation to C:\\Program Files\\{AppFolderName}",
                "Portable mode (creates .portable and data/ folder, zero registry writes)",
                "Destination folder (drag-and-drop from Explorer supported):",
                "Browse...",
                "Drag and drop any folder from Windows Explorer directly into this window",
                "System integration options:",
                $"Create desktop shortcut ({AppDisplayName}.lnk)",
                "Add to Windows Start menu and apps list",
                "Add Windows Firewall inbound and outbound exceptions",
                "Register unified certificate STORM CERTIFICATE (SIGNATURE)",
                $"Launch {AppDisplayName} after installation",
                "Enable long file paths (Windows LongPathsEnabled)",
                "Associate .pkg files with STORM PS4 PKG SENDER",
                "Cancel", "Close", "Install", "Done",
                "Stopping running processes...",
                "Registering STORM CERTIFICATE (SIGNATURE)...",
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
                "Registrar certificado STORM CERTIFICATE (SIGNATURE)",
                $"Iniciar {AppDisplayName} al finalizar",
                "Habilitar rutas largas (Windows LongPathsEnabled)",
                "Asociar archivos .pkg con STORM PS4 PKG SENDER",
                "Cancelar", "Cerrar", "Instalar", "Listo",
                "Deteniendo procesos en ejecución...",
                "Registrando STORM CERTIFICATE (SIGNATURE)...",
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
                "Enregistrer le certificat STORM CERTIFICATE (SIGNATURE)",
                $"Lancer {AppDisplayName} après l'installation",
                "Activer les chemins longs (Windows LongPathsEnabled)",
                "Associer les fichiers .pkg à STORM PS4 PKG SENDER",
                "Annuler", "Fermer", "Installer", "Terminé",
                "Arrêt des processus en cours...",
                "Enregistrement de STORM CERTIFICATE (SIGNATURE)...",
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
                "Registra certificato STORM CERTIFICATE (SIGNATURE)",
                $"Avvia {AppDisplayName} dopo l'installazione",
                "Abilita percorsi lunghi (Windows LongPathsEnabled)",
                "Associa i file .pkg a STORM PS4 PKG SENDER",
                "Annulla", "Chiudi", "Installa", "Fatto",
                "Arresto dei processi in esecuzione...",
                "Registrazione di STORM CERTIFICATE (SIGNATURE)...",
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
                "Registrar certificado STORM CERTIFICATE (SIGNATURE)",
                $"Iniciar {AppDisplayName} após a instalação",
                "Ativar caminhos longos (Windows LongPathsEnabled)",
                "Associar arquivos .pkg ao STORM PS4 PKG SENDER",
                "Cancelar", "Fechar", "Instalar", "Concluído",
                "Encerrando processos em execução...",
                "Registrando STORM CERTIFICATE (SIGNATURE)...",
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
                "Đăng ký chứng chỉ STORM CERTIFICATE (SIGNATURE)",
                $"Mở {AppDisplayName} sau khi cài đặt",
                "Bật đường dẫn dài (Windows LongPathsEnabled)",
                "Liên kết tệp .pkg với STORM PS4 PKG SENDER",
                "Hủy", "Đóng", "Cài đặt", "Hoàn tất",
                "Đang dừng các tiến trình đang chạy...",
                "Đang đăng ký STORM CERTIFICATE (SIGNATURE)...",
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
                "Зарэгістраваць сертыфікат STORM CERTIFICATE (SIGNATURE)",
                $"Запусціць {AppDisplayName} пасля ўсталёўкі",
                "Уключыць доўгія шляхі (Windows LongPathsEnabled)",
                "Асацыяваць файлы .pkg са STORM PS4 PKG SENDER",
                "Адмена", "Закрыць", "Усталяваць", "Гатова",
                "Спыненне запушчаных працэсаў...",
                "Рэгістрацыя сертыфіката STORM CERTIFICATE (SIGNATURE)...",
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
                "Зарегистрировать единый сертификат STORM CERTIFICATE (SIGNATURE)",
                $"Запустить {AppDisplayName} сразу после завершения установки",
                "Включить длинные пути (Windows LongPathsEnabled)",
                "Ассоциировать файлы .pkg со STORM PS4 PKG SENDER",
                "Отмена", "Закрыть", "Установить", "Готово",
                "Остановка запущенных процессов...",
                "Регистрация сертификата STORM CERTIFICATE (SIGNATURE)...",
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
                "Зареєструвати сертифікат STORM CERTIFICATE (SIGNATURE)",
                $"Запустити {AppDisplayName} після встановлення",
                "Увімкнути довгі шляхи (Windows LongPathsEnabled)",
                "Асоціювати файли .pkg зі STORM PS4 PKG SENDER",
                "Скасувати", "Закрити", "Встановити", "Готово",
                "Зупинка запущених процесів...",
                "Реєстрація сертифіката STORM CERTIFICATE (SIGNATURE)...",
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
                "سرٹیفکیٹ STORM CERTIFICATE (SIGNATURE) رجسٹر کریں",
                $"تنصیب کے بعد {AppDisplayName} چلائیں",
                "طویل فائل پاتھ فعال کریں (Windows LongPathsEnabled)",
                ".pkg فائلوں کو STORM PS4 PKG SENDER سے منسلک کریں",
                "منسوخ", "بند کریں", "انسٹال کریں", "مکمل",
                "چلنے والے عمل روکے جا رہے ہیں...",
                "STORM CERTIFICATE (SIGNATURE) رجسٹر کیا جا رہا ہے...",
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
                "تسجيل شهادة STORM CERTIFICATE (SIGNATURE)",
                $"تشغيل {AppDisplayName} بعد التثبيت",
                "تمكين المسارات الطويلة (Windows LongPathsEnabled)",
                "ربط ملفات .pkg ببرنامج STORM PS4 PKG SENDER",
                "إلغاء", "إغلاق", "تثبيت", "تم",
                "جارٍ إيقاف العمليات قيد التشغيل...",
                "جارٍ تسجيل STORM CERTIFICATE (SIGNATURE)...",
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
                "प्रमाणपत्र STORM CERTIFICATE (SIGNATURE) पंजीकृत करें",
                $"इंस्टॉलेशन के बाद {AppDisplayName} चलाएँ",
                "लंबे फ़ाइल पथ सक्षम करें (Windows LongPathsEnabled)",
                ".pkg फ़ाइलों को STORM PS4 PKG SENDER से संबद्ध करें",
                "रद्द करें", "बंद करें", "इंस्टॉल करें", "पूर्ण",
                "चल रही प्रक्रियाएँ रोकी जा रही हैं...",
                "STORM CERTIFICATE (SIGNATURE) पंजीकृत हो रहा है...",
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
                "STORM CERTIFICATE (SIGNATURE) সার্টিফিকেট নিবন্ধন করুন",
                $"ইনস্টল শেষে {AppDisplayName} চালু করুন",
                "দীর্ঘ ফাইল পাথ সক্রিয় করুন (Windows LongPathsEnabled)",
                ".pkg ফাইলগুলো STORM PS4 PKG SENDER এর সাথে যুক্ত করুন",
                "বাতিল", "বন্ধ করুন", "ইনস্টল করুন", "সম্পন্ন",
                "চলমান প্রসেস বন্ধ করা হচ্ছে...",
                "STORM CERTIFICATE (SIGNATURE) নিবন্ধন করা হচ্ছে...",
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
                "証明書 STORM CERTIFICATE (SIGNATURE) を登録",
                $"完了後に {AppDisplayName} を起動",
                "長いファイルパスを有効にする (Windows LongPathsEnabled)",
                ".pkg ファイルを STORM PS4 PKG SENDER に関連付ける",
                "キャンセル", "閉じる", "インストール", "完了",
                "実行中のプロセスを終了しています...",
                "STORM CERTIFICATE (SIGNATURE) を登録しています...",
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
                "注册统一证书 STORM CERTIFICATE (SIGNATURE)",
                $"安装完成后启动 {AppDisplayName}",
                "启用长文件路径支持 (Windows LongPathsEnabled)",
                "将 .pkg 文件关联到 STORM PS4 PKG SENDER",
                "取消", "关闭", "安装", "完成",
                "正在停止运行中的进程...",
                "正在注册 STORM CERTIFICATE (SIGNATURE)...",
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
            try { SetCurrentProcessExplicitAppUserModelID("STORM.PS4_PKG_SENDER.INSTALLER"); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:AppUserModelID] {ex.Message}"); }
            SetStyle(
                ControlStyles.AllPaintingInWmPaint
                | ControlStyles.OptimizedDoubleBuffer
                | ControlStyles.UserPaint,
                true);
            this.DoubleBuffered = true;
            UpdateStyles();
            if (!SystemInformation.HighContrast && SystemInformation.DragFullWindows)
            {
                this.Opacity = 0.0;
            }
            detectedInstallLocation = DetectExistingInstall();
            LoadEmbeddedAssets();
            SuspendLayout();
            InitializeComponent();
            headerPanel.SuspendLayout();
            bodyPanel.SuspendLayout();
            bottomPanel.SuspendLayout();
            try
            {
                DetectAndApplyDefaultLanguage();
                ApplyFont("Century Gothic", isPreview: false);
                ApplyTheme("STORM MIDNIGHT", isPreview: false);
                ApplyAccent(0, isPreview: false);
                ApplyEcosystemProfileDefaults();
            }
            finally
            {
                bottomPanel.ResumeLayout(false);
                bodyPanel.ResumeLayout(false);
                headerPanel.ResumeLayout(false);
                ResumeLayout(false);
                PerformLayout();
            }
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            if (this.Opacity >= 0.999) return;
            this.Update();
            _fadeTimer?.Stop();
            _fadeTimer?.Dispose();
            _fadeWatch = Stopwatch.StartNew();
            const double fadeDurationMs = 160.0;
            _fadeTimer = new System.Windows.Forms.Timer { Interval = 10 };
            _fadeTimer.Tick += (_, _) =>
            {
                if (IsDisposed)
                {
                    _fadeTimer?.Stop();
                    _fadeTimer?.Dispose();
                    _fadeTimer = null;
                    return;
                }
                double t = Math.Clamp((_fadeWatch?.Elapsed.TotalMilliseconds ?? fadeDurationMs) / fadeDurationMs, 0.0, 1.0);
                double eased = 1.0 - Math.Pow(1.0 - t, 3.0);
                this.Opacity = Math.Clamp(eased, 0.0, 1.0);
                if (t >= 1.0)
                {
                    this.Opacity = 1.0;
                    _fadeTimer?.Stop();
                    _fadeTimer?.Dispose();
                    _fadeTimer = null;
                }
            };
            _fadeTimer.Start();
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

        private static readonly string[] CanonicalThemeNames =
        {
            "STORM DAY", "STORM NIGHT", "STORM MIDNIGHT", "STORM DREAM", "STORM ELEMENTS",
            "STORM GOTHIC", "STORM ENERGY", "STORM BLADE", "STORM ELECTRO", "STORM FANTASY",
            "STORM CYBERPUNK 2077", "STORM WARHAMMER 40K", "STORM CITY"
        };

        private static readonly Color[] ThemeSwatches =
        {
            Color.FromArgb(248, 250, 253), // STORM DAY
            Color.FromArgb(6, 7, 10),      // STORM NIGHT
            Color.FromArgb(10, 9, 28),     // STORM MIDNIGHT
            Color.FromArgb(228, 210, 252), // STORM DREAM
            Color.FromArgb(239, 237, 228), // STORM ELEMENTS
            Color.FromArgb(16, 11, 20),    // STORM GOTHIC
            Color.FromArgb(9, 18, 30),     // STORM ENERGY
            Color.FromArgb(15, 18, 22),    // STORM BLADE
            Color.FromArgb(6, 21, 34),     // STORM ELECTRO
            Color.FromArgb(19, 14, 36),    // STORM FANTASY
            Color.FromArgb(8, 7, 12),      // STORM CYBERPUNK 2077
            Color.FromArgb(11, 9, 8),      // STORM WARHAMMER 40K
            Color.FromArgb(185, 195, 209)  // STORM CITY
        };

        private static string GetEcosystemProfilePath()
        {
            string appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
            return Path.Combine(appData, "STORM", "ecosystem_profile.json");
        }

        private static string MapThemeToDisplayName(string raw)
        {
            string k = raw.Trim().ToLowerInvariant();
            if (k.StartsWith("storm ")) k = k.Substring(6);
            else if (k.StartsWith("storm-") || k.StartsWith("storm_")) k = k.Substring(6);
            k = k.Replace(' ', '_').Replace('-', '_');
            return k switch
            {
                "day" or "t01" => "STORM DAY",
                "night" or "t02" => "STORM NIGHT",
                "midnight" or "t03" => "STORM MIDNIGHT",
                "dream" or "t04" => "STORM DREAM",
                "elements" or "elemental" or "t05" => "STORM ELEMENTS",
                "gothic" or "t06" => "STORM GOTHIC",
                "energy" or "t07" => "STORM ENERGY",
                "blade" or "dark" or "t08" => "STORM BLADE",
                "electro" or "storm" or "matrix" or "t09" => "STORM ELECTRO",
                "fantasy" or "t10" => "STORM FANTASY",
                "cyberpunk_2077" or "cyberpunk" or "t11" => "STORM CYBERPUNK 2077",
                "warhammer_40k" or "warhammer" or "warhammer40k" or "t12" => "STORM WARHAMMER 40K",
                "city" or "t13" => "STORM CITY",
                _ => "STORM MIDNIGHT"
            };
        }

        private static string MapDisplayNameToThemeId(string displayName)
        {
            return displayName.Trim().ToUpperInvariant() switch
            {
                "STORM DAY" or "DAY" => "day",
                "STORM NIGHT" or "NIGHT" => "night",
                "STORM MIDNIGHT" or "MIDNIGHT" => "midnight",
                "STORM DREAM" or "DREAM" => "dream",
                "STORM ELEMENTS" or "ELEMENTS" or "ELEMENTAL" => "elements",
                "STORM GOTHIC" or "GOTHIC" => "gothic",
                "STORM ENERGY" or "ENERGY" => "energy",
                "STORM BLADE" or "BLADE" or "DARK" => "blade",
                "STORM ELECTRO" or "ELECTRO" or "STORM" => "electro",
                "STORM FANTASY" or "FANTASY" => "fantasy",
                "STORM CYBERPUNK 2077" or "CYBERPUNK" => "cyberpunk_2077",
                "STORM WARHAMMER 40K" or "WARHAMMER 40K" => "warhammer_40k",
                "STORM CITY" or "CITY" => "city",
                _ => "midnight"
            };
        }

        private void ApplyEcosystemProfileDefaults()
        {
            try
            {
                string path = GetEcosystemProfilePath();
                if (!File.Exists(path)) return;
                var node = JsonNode.Parse(File.ReadAllText(path)) as JsonObject;
                if (node == null) return;
                string? cs = node["change_source"]?.GetValue<string>();
                if (!string.Equals(cs, "user_appearance", StringComparison.OrdinalIgnoreCase))
                    return;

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
                    string mapped = MapThemeToDisplayName(themeRaw);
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
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:ApplyEcosystemProfileDefaults] {ex.Message}"); }
        }

        private void SaveEcosystemProfileNonClobbering()
        {
            if (!_userChangedAppearance) return;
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
                    catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:ParseEcosystemProfile] {ex.Message}"); }
                }
                long prevRev = obj["appearance_rev"]?.GetValue<long>() ?? 0;
                string nowIso = DateTime.UtcNow.ToString("O");
                obj["theme"] = MapDisplayNameToThemeId(_committedTheme);
                obj["accent"] = CanonicalAccentHex[Math.Clamp(_committedAccentIndex, 0, CanonicalAccentHex.Length - 1)].ToUpperInvariant();
                obj["font"] = _committedFont;
                obj["language"] = currentPack.Code;
                obj["design_system"] = "STORM PRISM";
                obj["design_system_version"] = "5.0.0";
                obj["designSystem"] = "STORM PRISM";
                obj["change_source"] = "user_appearance";
                obj["appearance_rev"] = prevRev + 1;
                obj["appearance_changed_at"] = nowIso;
                obj["source_app"] = "STORM_PS4_PKG_SENDER";
                obj["updated_by"] = AppDisplayName;
                obj["updatedBy"] = AppDisplayName;
                obj["updated_at"] = nowIso;
                string tmp = path + ".tmp";
                File.WriteAllText(tmp, obj.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
                File.Move(tmp, path, overwrite: true);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:SaveEcosystemProfile] {ex.Message}"); }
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
                    f = new Font(spec.SystemName, 8.8f, FontStyle.Regular);
                }
                _dropdownFontCache[index] = f;
                return f;
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:GetDropdownItemFont] {ex.Message}"); return null; }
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
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:BuildInstalledFontSet] {ex.Message}"); }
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
                    FontStyle actual;
                    using (var ff = new FontFamily(spec.SystemName))
                    {
                        actual = ff.IsStyleAvailable(style) ? style : FontStyle.Regular;
                    }
                    f = new Font(spec.SystemName, size, actual);
                }
            }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine($"[StormInstaller:CreateOwnedFont] {ex.Message}");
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
                foreach (var f in _footerFonts) f.Dispose();
                _footerFonts.Clear();
                foreach (var f in _dropdownFontCache.Values) f.Dispose();
                _dropdownFontCache.Clear();
                _fadeTimer?.Stop();
                _fadeTimer?.Dispose();
                _fadeTimer = null;
                _dotTileBrush?.Dispose();
                _dotTileBrush = null;
                _dotTileBmp?.Dispose();
                _dotTileBmp = null;
                _headerLogoBitmap?.Dispose();
                _headerLogoBitmap = null;
                _installCts?.Dispose();
                _installCts = null;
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
            foreach (var root in new[] { Registry.CurrentUser, Registry.LocalMachine })
            {
                foreach (var sub in new[] { UninstallSubKey, LegacyUninstallSubKey })
                {
                    try
                    {
                        using var k = root.OpenSubKey(sub);
                        var loc = k?.GetValue("InstallLocation") as string;
                        if (!string.IsNullOrWhiteSpace(loc)) return loc;
                    }
                    catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:DetectExistingInstall] {ex.Message}"); }
                }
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
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:LoadEmbeddedAssets] {ex.Message}"); }
        }

        private static int ColorToColorRef(Color c) => c.R | (c.G << 8) | (c.B << 16);

        private void ApplyDwmChromeColors(Color captionColor)
        {
            if (!IsHandleCreated) return;
            try
            {
                int dark = isDayTheme ? 0 : 1;
                DwmSetWindowAttribute(this.Handle, DWMWA_USE_IMMERSIVE_DARK_MODE, ref dark, sizeof(int));
                int corner = DWMWCP_ROUND;
                DwmSetWindowAttribute(this.Handle, DWMWA_WINDOW_CORNER_PREFERENCE, ref corner, sizeof(int));
                int capRef = ColorToColorRef(captionColor);
                DwmSetWindowAttribute(this.Handle, DWMWA_CAPTION_COLOR, ref capRef, sizeof(int));
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:ApplyDwmChromeColors] {ex.Message}"); }
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            try
            {
                ApplyDwmChromeColors(headerPanel?.BackColor ?? Color.FromArgb(18, 16, 48));
                try { RevokeDragDrop(this.Handle); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:RevokeDragDrop] {ex.Message}"); }
                DragAcceptFiles(this.Handle, true);
                ChangeWindowMessageFilterEx(this.Handle, WM_DROPFILES, MSGFLT_ALLOW, IntPtr.Zero);
                ChangeWindowMessageFilterEx(this.Handle, WM_COPYDATA, MSGFLT_ALLOW, IntPtr.Zero);
                ChangeWindowMessageFilterEx(this.Handle, WM_COPYGLOBALDATA, MSGFLT_ALLOW, IntPtr.Zero);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:OnHandleCreated] {ex.Message}"); }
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
            if (rect.Width <= 0 || rect.Height <= 0) return path;
            int maxR = Math.Min(rect.Width, rect.Height) / 2;
            int r = Math.Clamp(radius, 0, Math.Max(0, maxR));
            if (r <= 0) { path.AddRectangle(rect); return path; }
            int d = r * 2;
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
            this.AllowDrop = false;
            this.BackColor = Color.FromArgb(10, 9, 28);
            this.ForeColor = Color.FromArgb(255, 255, 255);
            this.Font = new Font("Century Gothic", 9.3f, FontStyle.Regular);

            headerPanel = new StormBufferedPanel
            {
                Location = new Point(0, 0),
                Size = new Size(840, 92),
                BackColor = Color.FromArgb(18, 16, 48)
            };
            headerPanel.Paint += (s, e) =>
            {
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                e.Graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
                PaintOpticalDotGrid(e.Graphics, headerPanel);
                // STORM PRISM 5.0.0 ambient radial accent tint + top specular glass rim
                using (var glowPath = new GraphicsPath())
                {
                    glowPath.AddEllipse(-60, -70, 520, 210);
                    using var pgb = new PathGradientBrush(glowPath)
                    {
                        CenterColor = Color.FromArgb(isDayTheme ? 24 : 38, currentAccent),
                        SurroundColors = new[] { Color.Transparent }
                    };
                    e.Graphics.FillPath(pgb, glowPath);
                }
                using (var rim = new Pen(isDayTheme ? Color.FromArgb(180, 255, 255, 255) : Color.FromArgb(56, 196, 181, 253), 1f))
                {
                    e.Graphics.DrawLine(rim, 0, 0, headerPanel.Width, 0);
                }
                if (_headerLogoBitmap != null)
                {
                    int logoX = _headerRtl ? (headerPanel.Width - 74) : 20;
                    e.Graphics.DrawImage(_headerLogoBitmap, new Rectangle(logoX, 17, 56, 56));
                }
                using var p = new Pen(currentAccent, 2f);
                e.Graphics.DrawLine(p, 0, headerPanel.Height - 1, headerPanel.Width, headerPanel.Height - 1);
            };

            lblTitle = new Label
            {
                Text = AppDisplayName,
                Font = new Font("Century Gothic", 15.0f, FontStyle.Bold),
                ForeColor = Color.White,
                BackColor = Color.Transparent,
                AutoSize = true,
                UseMnemonic = false,
                Location = new Point(88, 18)
            };
            headerPanel.Controls.Add(lblTitle);

            lblSubtitle = new Label
            {
                Text = $"Setup wizard - {AppVersion}",
                Font = new Font("Century Gothic", 9.0f, FontStyle.Regular),
                ForeColor = Color.FromArgb(167, 139, 250),
                BackColor = Color.Transparent,
                AutoSize = true,
                UseMnemonic = false,
                Location = new Point(90, 48)
            };
            headerPanel.Controls.Add(lblSubtitle);

            cmbLang = new StormComboBox
            {
                Location = new Point(432, 16),
                Size = new Size(194, 24),
                BackColor = Color.FromArgb(30, 24, 56),
                ForeColor = Color.White
            };
            foreach (var lp in Languages) cmbLang.Items.Add(lp.Endonym);
            cmbLang.HoverPreviewChanged += idx =>
                ApplyLanguage(Languages[Math.Clamp(idx, 0, Languages.Length - 1)], isPreview: true);
            cmbLang.CommittedIndexChanged += idx =>
            {
                _userChangedAppearance = true;
                _committedLangIndex = Math.Clamp(idx, 0, Languages.Length - 1);
                ApplyLanguage(Languages[_committedLangIndex], isPreview: false);
            };
            cmbLang.PreviewReverted += _ =>
                ApplyLanguage(Languages[_committedLangIndex], isPreview: false);
            headerPanel.Controls.Add(cmbLang);

            cmbTheme = new StormComboBox
            {
                Location = new Point(632, 16),
                Size = new Size(188, 24),
                BackColor = Color.FromArgb(30, 24, 56),
                ForeColor = Color.White,
                SwatchResolver = idx => (idx >= 0 && idx < ThemeSwatches.Length) ? ThemeSwatches[idx] : null
            };
            cmbTheme.Items.AddRange(CanonicalThemeNames);
            cmbTheme.SetCommittedIndex(2);
            cmbTheme.HoverPreviewChanged += idx =>
                ApplyTheme(cmbTheme.Items[idx]?.ToString() ?? _committedTheme, isPreview: true);
            cmbTheme.CommittedIndexChanged += idx =>
            {
                _userChangedAppearance = true;
                _committedTheme = cmbTheme.Items[idx]?.ToString() ?? "STORM MIDNIGHT";
                ApplyTheme(_committedTheme, isPreview: false);
            };
            cmbTheme.PreviewReverted += _ =>
                ApplyTheme(_committedTheme, isPreview: false);
            headerPanel.Controls.Add(cmbTheme);

            cmbAccent = new StormComboBox
            {
                Location = new Point(432, 48),
                Size = new Size(194, 24),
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
                _userChangedAppearance = true;
                _committedAccentIndex = Math.Clamp(idx, 0, AccentPalette.Length - 1);
                ApplyAccent(_committedAccentIndex, isPreview: false);
            };
            cmbAccent.PreviewReverted += _ => ApplyAccent(_committedAccentIndex, isPreview: false);
            headerPanel.Controls.Add(cmbAccent);

            cmbFont = new StormComboBox
            {
                Location = new Point(632, 48),
                Size = new Size(188, 24),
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
                _userChangedAppearance = true;
                _committedFont = cmbFont.Items[idx]?.ToString() ?? "Century Gothic";
                ApplyFont(_committedFont, isPreview: false);
            };
            cmbFont.PreviewReverted += _ =>
                ApplyFont(_committedFont, isPreview: false);
            headerPanel.Controls.Add(cmbFont);
            this.Controls.Add(headerPanel);

            bodyPanel = new StormBufferedPanel
            {
                Location = new Point(22, 102),
                Size = new Size(796, 408 + extraH),
                BackColor = Color.FromArgb(10, 9, 28)
            };
            bodyPanel.Paint += (s, e) =>
            {
                PaintOpticalDotGrid(e.Graphics, bodyPanel);
            };

            lblModeTitle = new Label { Font = new Font("Century Gothic", 9.5f, FontStyle.Bold), BackColor = Color.Transparent, Location = new Point(0, 0), UseMnemonic = false, AutoSize = false, Size = new Size(792, 22) };
            bodyPanel.Controls.Add(lblModeTitle);

            rbStandard = new StormRadioButton { Checked = true, Location = new Point(8, 24), Size = new Size(784, 24), BackColor = Color.FromArgb(10, 9, 28), ForeColor = Color.White };
            rbStandard.CheckedChanged += Mode_CheckedChanged;
            bodyPanel.Controls.Add(rbStandard);

            rbPortable = new StormRadioButton { Checked = false, Location = new Point(8, 50), Size = new Size(784, 24), BackColor = Color.FromArgb(10, 9, 28), ForeColor = Color.White };
            rbPortable.CheckedChanged += Mode_CheckedChanged;
            bodyPanel.Controls.Add(rbPortable);

            lblPathTitle = new Label { Font = new Font("Century Gothic", 9.5f, FontStyle.Bold), BackColor = Color.Transparent, Location = new Point(0, 82), UseMnemonic = false, AutoSize = false, Size = new Size(792, 22) };
            bodyPanel.Controls.Add(lblPathTitle);

            txtInstallPath = new StormTextBox
            {
                Text = GetDefaultStandardPath(detectedInstallLocation),
                Location = new Point(4, 103),
                Size = new Size(656, 32),
                BackColor = Color.FromArgb(10, 9, 28),
                InputBackColor = Color.FromArgb(24, 22, 62),
                ForeColor = Color.White,
                Font = new Font("Century Gothic", 9.5f, FontStyle.Regular)
            };
            bodyPanel.Controls.Add(txtInstallPath);

            btnBrowse = new VolumetricButton { Location = new Point(668, 103), Size = new Size(124, 32), BackColor = Color.FromArgb(10, 9, 28), ForeColor = Color.White };
            btnBrowse.Click += BtnBrowse_Click;
            bodyPanel.Controls.Add(btnBrowse);

            lblDropHint = new Label { Font = new Font("Century Gothic", 8.4f, FontStyle.Italic), BackColor = Color.Transparent, Location = new Point(4, 138), UseMnemonic = false, AutoSize = false, Size = new Size(788, 20) };
            bodyPanel.Controls.Add(lblDropHint);

            lblOptionsTitle = new Label { Font = new Font("Century Gothic", 9.5f, FontStyle.Bold), BackColor = Color.Transparent, Location = new Point(0, 164), UseMnemonic = false, AutoSize = false, Size = new Size(792, 22) };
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
                allOptions[i].BackColor = Color.FromArgb(10, 9, 28);
                bodyPanel.Controls.Add(allOptions[i]);
            }

            progressBar = new StormProgressBar
            {
                Location = new Point(4, 340 + extraH),
                Size = new Size(788, 16),
                BackColor = Color.FromArgb(10, 9, 28),
                TrackBackColor = Color.FromArgb(24, 22, 62),
                AccentColor = currentAccent,
                Visible = false
            };
            bodyPanel.Controls.Add(progressBar);

            lblStatus = new Label { Text = "", Location = new Point(4, 360 + extraH), Size = new Size(708, 24), Font = new Font("Century Gothic", 9.0f, FontStyle.Bold), BackColor = Color.Transparent, UseMnemonic = false, Visible = false };
            bodyPanel.Controls.Add(lblStatus);

            lblPercent = new Label
            {
                Text = "0%",
                Location = new Point(712, 360 + extraH),
                Size = new Size(80, 24),
                Font = new Font("Century Gothic", 9.0f, FontStyle.Bold),
                BackColor = Color.Transparent,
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

            bottomPanel = new StormBufferedPanel { Dock = DockStyle.Bottom, Height = 64, BackColor = Color.FromArgb(18, 16, 48) };
            bottomPanel.Paint += (s, e) =>
            {
                PaintOpticalDotGrid(e.Graphics, bottomPanel);
                using var rim = new Pen(isDayTheme ? Color.FromArgb(42, 15, 23, 42) : Color.FromArgb(48, 196, 181, 253), 1f);
                e.Graphics.DrawLine(rim, 0, 0, bottomPanel.Width, 0);
            };
            lblPrismFooter = new Label
            {
                Text = FormatPrismFooter("ru"),
                Location = new Point(22, 18),
                Size = new Size(478, 28),
                AutoSize = false,
                AutoEllipsis = true,
                TextAlign = ContentAlignment.MiddleLeft,
                BackColor = Color.Transparent,
                ForeColor = Color.White,
                Font = CreateOwnedFont(_footerFonts, ResolveFontSpec("Century Gothic"), 8.5f, FontStyle.Bold),
                UseMnemonic = false
            };
            bottomPanel.Controls.Add(lblPrismFooter);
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

        private static string FormatPrismFooter(string langCode)
        {
            string dev = (langCode ?? "en").ToLowerInvariant() switch
            {
                "ru" => "Разработано STORM TEAM",
                "uk" => "Розроблено STORM TEAM",
                "be" => "Распрацавана STORM TEAM",
                "de" => "Entwickelt von STORM TEAM",
                "es" => "Desarrollado por STORM TEAM",
                "fr" => "Développé par STORM TEAM",
                "it" => "Sviluppato da STORM TEAM",
                "pt" or "pt-br" => "Desenvolvido por STORM TEAM",
                "vi" => "Phát triển bởi STORM TEAM",
                "ar" => "تطوير STORM TEAM",
                "ur" => "تیاری: STORM TEAM",
                "hi" => "STORM TEAM द्वारा विकसित",
                "bn" => "STORM TEAM দ্বারা তৈরি",
                "ja" => "開発: STORM TEAM",
                "zh" => "由 STORM TEAM 开发",
                _ => "Developed by STORM TEAM",
            };
            return $"STORM PS4 PKG SENDER {AppVersion} | {dev} | \u00A9 {DateTime.Now.Year} STORM TEAM";
        }

        private void LayoutPrismFooter((FontFamily? EmbeddedFamily, string SystemName) spec, string langCode, bool rtl)
        {
            if (lblPrismFooter == null || bottomPanel == null) return;
            lblPrismFooter.Text = FormatPrismFooter(langCode);
            var r = rtl ? RightToLeft.Yes : RightToLeft.No;
            if (lblPrismFooter.RightToLeft != r) lblPrismFooter.RightToLeft = r;

            int maxW = Math.Max(320, bottomPanel.Width - 362);
            var nextFooter = new List<Font>();
            Font? chosen = null;
            float[] sizes = { 8.5f, 8.3f, 8.1f, 7.9f, 7.7f, 7.5f, 7.3f, 7.1f, 6.9f, 6.8f };
            foreach (float sz in sizes)
            {
                var cand = CreateOwnedFont(nextFooter, spec, sz, FontStyle.Bold);
                var measured = TextRenderer.MeasureText(lblPrismFooter.Text, cand, new Size(int.MaxValue, int.MaxValue), TextFormatFlags.SingleLine);
                chosen = cand;
                if (measured.Width <= maxW) break;
            }
            if (chosen != null)
            {
                lblPrismFooter.Font = chosen;
            }
            RetainLiveFontsAndDisposeUnused(_footerFonts, nextFooter);

            lblPrismFooter.Width = maxW;
            lblPrismFooter.Height = 28;
            lblPrismFooter.Top = Math.Max(0, (bottomPanel.Height - lblPrismFooter.Height) / 2);
            // Keep MiddleLeft: WinForms Control.RtlTranslateContent mirrors it to MiddleRight when RightToLeft == Yes
            lblPrismFooter.TextAlign = ContentAlignment.MiddleLeft;
            lblPrismFooter.Left = rtl ? bottomPanel.Width - 22 - maxW : 22;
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
            txtInstallPath.Left = lp.Rtl ? 136 : 4;
            btnBrowse.Left = lp.Rtl ? 4 : 668;
            btnInstall.Left = lp.Rtl ? 20 : 658;
            btnCancel.Left = lp.Rtl ? 192 : 516;
            lblStatus.Left = lp.Rtl ? 84 : 4;
            lblPercent.Left = lp.Rtl ? 4 : 712;
            lblPercent.TextAlign = lp.Rtl ? ContentAlignment.TopLeft : ContentAlignment.TopRight;
            LayoutPrismFooter(ResolveFontSpec(_committedFont), lp.Code, lp.Rtl);
            progressBar.Invalidate();
            if (lblSubtitle.RightToLeft != rtl) lblSubtitle.RightToLeft = rtl;
            _headerRtl = lp.Rtl;
            foreach (Control hc in new Control[] { lblTitle, lblSubtitle, cmbLang, cmbTheme, cmbAccent, cmbFont })
            {
                if (hc.RightToLeft != rtl) hc.RightToLeft = rtl;
            }
            int hdrW = headerPanel.Width;
            lblTitle.Left = lp.Rtl ? Math.Max(420, hdrW - 88 - lblTitle.PreferredWidth) : 88;
            lblSubtitle.Left = lp.Rtl ? Math.Max(420, hdrW - 90 - lblSubtitle.PreferredWidth) : 90;
            cmbLang.Left = lp.Rtl ? 214 : 432;
            cmbTheme.Left = lp.Rtl ? 20 : 632;
            cmbAccent.Left = lp.Rtl ? 214 : 432;
            cmbFont.Left = lp.Rtl ? 20 : 632;
            headerPanel.Invalidate();
            btnBrowse.Invalidate(); btnCancel.Invalidate(); btnInstall.Invalidate();
            rbStandard.Invalidate(); rbPortable.Invalidate();
            foreach (var cb in new[] { chkDesktop, chkStartMenu, chkFirewall, chkInstallCert, chkRunAfter, chkLongPaths, chkAssocPkg })
                cb.Invalidate();
        }

        // Law 89 / DEF-043: Cached phase-aligned 22px STORM PRISM Optical Dot-Field shared across all chrome panels
        private TextureBrush EnsureDotTileBrush()
        {
            if (_dotTileBrush != null && _dotTileBmp != null && _dotTileIsDay == isDayTheme)
                return _dotTileBrush;
            _dotTileBrush?.Dispose();
            _dotTileBmp?.Dispose();
            const int step = OpticalDotGridStepPx;
            var bmp = new Bitmap(step, step, System.Drawing.Imaging.PixelFormat.Format32bppPArgb);
            Color dotCol = isDayTheme ? Color.FromArgb(18, 15, 23, 42) : Color.FromArgb(15, 255, 255, 255);
            using (var tg = Graphics.FromImage(bmp))
            {
                tg.Clear(Color.Transparent);
                using var dotBrush = new SolidBrush(dotCol);
                tg.FillRectangle(dotBrush, 0, 0, 2, 2);
            }
            _dotTileBmp = bmp;
            _dotTileIsDay = isDayTheme;
            _dotTileBrush = new TextureBrush(bmp, WrapMode.Tile);
            return _dotTileBrush;
        }

        private void PaintOpticalDotGrid(Graphics g, Control surface)
        {
            const int step = OpticalDotGridStepPx;
            var brush = EnsureDotTileBrush();
            int ox = 0;
            int oy = 0;
            if (IsHandleCreated && surface.IsHandleCreated)
            {
                try
                {
                    var pt = this.PointToClient(surface.PointToScreen(Point.Empty));
                    ox = pt.X;
                    oy = pt.Y;
                }
                catch (Exception ex)
                {
                    System.Diagnostics.Debug.WriteLine($"[StormInstaller:PaintOpticalDotGrid] {ex.Message}");
                }
            }
            int phaseX = (11 - (ox % step) + step) % step;
            int phaseY = (11 - (oy % step) + step) % step;
            var state = g.Save();
            try
            {
                g.TranslateTransform(phaseX, phaseY);
                g.FillRectangle(brush, -phaseX, -phaseY, surface.ClientSize.Width + step, surface.ClientSize.Height + step);
            }
            finally
            {
                g.Restore(state);
            }
        }

        private void ApplyTheme(string theme, bool isPreview = false)
        {
            string norm = MapThemeToDisplayName(theme);
            if (!isPreview) _committedTheme = norm;
            isDayTheme = norm is "STORM DAY" or "STORM DREAM" or "STORM ELEMENTS" or "STORM CITY";
            (Color bg, Color hdr, Color fg, Color inputBg) = norm switch
            {
                "STORM DAY" => (Color.FromArgb(248, 250, 253), Color.FromArgb(238, 243, 250), Color.FromArgb(0, 0, 0), Color.White),
                "STORM NIGHT" => (Color.FromArgb(6, 7, 10), Color.FromArgb(13, 16, 22), Color.FromArgb(255, 255, 255), Color.FromArgb(20, 24, 33)),
                "STORM MIDNIGHT" => (Color.FromArgb(10, 9, 28), Color.FromArgb(18, 16, 48), Color.FromArgb(255, 255, 255), Color.FromArgb(24, 22, 62)),
                "STORM DREAM" => (Color.FromArgb(228, 210, 252), Color.FromArgb(215, 191, 248), Color.FromArgb(0, 0, 0), Color.FromArgb(247, 238, 255)),
                "STORM ELEMENTS" => (Color.FromArgb(239, 237, 228), Color.FromArgb(227, 223, 210), Color.FromArgb(0, 0, 0), Color.FromArgb(252, 251, 247)),
                "STORM GOTHIC" => (Color.FromArgb(16, 11, 20), Color.FromArgb(26, 18, 33), Color.FromArgb(255, 255, 255), Color.FromArgb(33, 23, 43)),
                "STORM ENERGY" => (Color.FromArgb(9, 18, 30), Color.FromArgb(16, 30, 48), Color.FromArgb(255, 255, 255), Color.FromArgb(21, 39, 62)),
                "STORM BLADE" => (Color.FromArgb(15, 18, 22), Color.FromArgb(24, 28, 34), Color.FromArgb(255, 255, 255), Color.FromArgb(31, 37, 45)),
                "STORM ELECTRO" => (Color.FromArgb(6, 21, 34), Color.FromArgb(11, 34, 54), Color.FromArgb(255, 255, 255), Color.FromArgb(16, 45, 71)),
                "STORM FANTASY" => (Color.FromArgb(19, 14, 36), Color.FromArgb(29, 22, 54), Color.FromArgb(255, 255, 255), Color.FromArgb(37, 28, 69)),
                "STORM CYBERPUNK 2077" => (Color.FromArgb(8, 7, 12), Color.FromArgb(20, 8, 14), Color.FromArgb(255, 255, 255), Color.FromArgb(29, 12, 20)),
                "STORM WARHAMMER 40K" => (Color.FromArgb(11, 9, 8), Color.FromArgb(22, 16, 14), Color.FromArgb(255, 255, 255), Color.FromArgb(31, 22, 19)),
                "STORM CITY" => (Color.FromArgb(185, 195, 209), Color.FromArgb(168, 180, 197), Color.FromArgb(0, 0, 0), Color.FromArgb(211, 220, 231)),
                _ => (Color.FromArgb(10, 9, 28), Color.FromArgb(18, 16, 48), Color.FromArgb(255, 255, 255), Color.FromArgb(24, 22, 62))
            };
            this.BackColor = bg;
            headerPanel.BackColor = hdr;
            bodyPanel.BackColor = bg;
            bottomPanel.BackColor = hdr;
            lblTitle.ForeColor = fg; lblModeTitle.ForeColor = fg; lblPathTitle.ForeColor = fg; lblOptionsTitle.ForeColor = fg;
            lblDropHint.ForeColor = isDayTheme ? Color.FromArgb(3, 105, 161) : Color.FromArgb(56, 189, 248);
            lblSubtitle.ForeColor = isDayTheme ? Color.FromArgb(71, 85, 105) : currentAccent;
            if (lblPrismFooter != null) lblPrismFooter.ForeColor = fg;
            txtInstallPath.BackColor = bg;
            txtInstallPath.InputBackColor = inputBg;
            txtInstallPath.IsDayTheme = isDayTheme;
            txtInstallPath.AccentColor = currentAccent;
            txtInstallPath.ForeColor = fg;
            txtInstallPath.Invalidate();
            Color cbBg = isDayTheme ? Color.White : Color.FromArgb(24, 22, 62);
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
                ApplyDwmChromeColors(hdr);
            }
            headerPanel.Invalidate();
            bodyPanel.Invalidate();
            bottomPanel.Invalidate();
        }

        private static void CollectLiveFonts(Control root, HashSet<Font> live)
        {
            if (root.Font != null) live.Add(root.Font);
            if (root is StormComboBox scb && scb.RenderFont != null) live.Add(scb.RenderFont);
            foreach (Control child in root.Controls)
                CollectLiveFonts(child, live);
        }

        private void RetainLiveFontsAndDisposeUnused(List<Font> bucket, List<Font> candidates)
        {
            var live = new HashSet<Font>(ReferenceEqualityComparer.Instance);
            CollectLiveFonts(this, live);
            var kept = new List<Font>();
            var seen = new HashSet<Font>(ReferenceEqualityComparer.Instance);
            foreach (var f in bucket)
            {
                if (live.Contains(f)) { if (seen.Add(f)) kept.Add(f); }
                else f.Dispose();
            }
            foreach (var f in candidates)
            {
                if (live.Contains(f)) { if (seen.Add(f)) kept.Add(f); }
                else f.Dispose();
            }
            bucket.Clear();
            bucket.AddRange(kept);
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
            LayoutPrismFooter(spec, currentPack.Code, currentPack.Rtl);
            btnCancel.Font = CreateOwnedFont(nextContent, spec, 9.5f, FontStyle.Regular);
            btnInstall.Font = CreateOwnedFont(nextContent, spec, 9.8f, FontStyle.Bold);
            var renderF = CreateOwnedFont(nextContent, spec, 8.5f, FontStyle.Regular);
            foreach (var cmb in new[] { cmbLang, cmbTheme, cmbAccent, cmbFont })
                cmb.RenderFont = renderF;

            RetainLiveFontsAndDisposeUnused(_contentFonts, nextContent);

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
                RetainLiveFontsAndDisposeUnused(_chromeFonts, nextChrome);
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
                    LaunchAppDeElevated(targetExe, targetDir);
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
                    try { p.Kill(); p.WaitForExit(1500); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:KillProcess] {ex.Message}"); }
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
                    catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:InstallCert] Warning: {ex.Message}"); }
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
                    if (!outPath.StartsWith(root, StringComparison.OrdinalIgnoreCase))
                        throw new InvalidOperationException($"Blocked unsafe archive entry path: {entry.FullName}");
                    if (string.IsNullOrEmpty(entry.Name)) { Directory.CreateDirectory(outPath); continue; }
                    string? dir = Path.GetDirectoryName(outPath);
                    if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                    try { entry.ExtractToFile(outPath, overwrite: true); }
                    catch (IOException)
                    {
                        try { File.Move(outPath, outPath + ".old_storm", overwrite: true); entry.ExtractToFile(outPath, overwrite: true); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:ExtractOldStormFallback] {ex.Message}"); }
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
            try { DeleteFileW(targetExe + ":Zone.Identifier"); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:DeleteZoneIdentifier] {ex.Message}"); }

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
                catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:CopyUninstallExe] {ex.Message}"); }

                try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM_PS4_PKG_SENDER", throwOnMissingSubKey: false); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:DeleteLegacyUninstallKey] {ex.Message}"); }
                try
                {
                    string legacyExe = Path.Combine(opts.TargetDir, "storm_ps4_pkg_sender.exe");
                    if (File.Exists(legacyExe)) File.Delete(legacyExe);
                }
                catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:DeleteLegacyExe] {ex.Message}"); }
                try
                {
                    string legacyStartLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), $"{AppDisplayName}.lnk");
                    if (File.Exists(legacyStartLnk)) File.Delete(legacyStartLnk);
                }
                catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:DeleteLegacyStartLnk] {ex.Message}"); }
                using var key = Registry.CurrentUser.CreateSubKey(UninstallSubKey);
                key?.SetValue("DisplayName", AppDisplayName);
                key?.SetValue("DisplayVersion", AppVersion);
                key?.SetValue("Publisher", "STORM TEAM");
                key?.SetValue("DisplayIcon", File.Exists(targetIco) ? $"{targetIco},0" : $"{targetExe},0");
                key?.SetValue("InstallLocation", opts.TargetDir);
                key?.SetValue("UninstallString", $"\"{uninstExe}\" --uninstall");

                try
                {
                    using var appKey = Registry.CurrentUser.CreateSubKey(StormAppRegSubKey);
                    appKey?.SetValue("DisplayName", AppDisplayName);
                    appKey?.SetValue("Version", AppVersion);
                    appKey?.SetValue("InstallLocation", opts.TargetDir);
                    appKey?.SetValue("ExePath", targetExe);
                    appKey?.SetValue("UriScheme", "storm://ps4-pkg-sender/");
                    UpdateInstalledAppsRegistry(opts.TargetDir, targetExe, remove: false);
                }
                catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:StormAppRegSubKey] {ex.Message}"); }
            }

            if (opts.EnableLongPaths)
            {
                try
                {
                    using var fsKey = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\FileSystem", writable: true);
                    fsKey?.SetValue("LongPathsEnabled", 1, RegistryValueKind.DWord);
                }
                catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:EnableLongPaths] {ex.Message}"); }
            }

            bool assocChanged = false;
            if (!opts.Portable && opts.AssocPkg)
            {
                try
                {
                    string expectedIcon = File.Exists(targetIco) ? $"{targetIco},0" : $"{targetExe},0";
                    string expectedCmd = $"\"{targetExe}\" \"%1\"";
                    using var extKey = Registry.CurrentUser.CreateSubKey(@"Software\Classes\.pkg");
                    if (!string.Equals(extKey?.GetValue("") as string, "STORM.PS4.PKG", StringComparison.OrdinalIgnoreCase))
                    {
                        extKey?.SetValue("", "STORM.PS4.PKG");
                        assocChanged = true;
                    }
                    using var progKey = Registry.CurrentUser.CreateSubKey(@"Software\Classes\STORM.PS4.PKG");
                    progKey?.SetValue("", "PlayStation 4 Package (PKG)");
                    using var iconKey = progKey?.CreateSubKey("DefaultIcon");
                    if (!string.Equals(iconKey?.GetValue("") as string, expectedIcon, StringComparison.OrdinalIgnoreCase))
                    {
                        iconKey?.SetValue("", expectedIcon);
                        assocChanged = true;
                    }
                    using var cmdKey = progKey?.CreateSubKey(@"shell\open\command");
                    if (!string.Equals(cmdKey?.GetValue("") as string, expectedCmd, StringComparison.OrdinalIgnoreCase))
                    {
                        cmdKey?.SetValue("", expectedCmd);
                        assocChanged = true;
                    }
                }
                catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:AssocPkg] Warning: {ex.Message}"); }
            }

            if (opts.FirewallRules)
            {
                onProgress?.Invoke(95, "firewall");
                AddFirewallRules(targetExe, AppDisplayName);
            }

            if (assocChanged)
            {
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST | SHCNF_FLUSHNOWAIT, IntPtr.Zero, IntPtr.Zero);
            }
            if (opts.DesktopShortcut)
            {
                string desktopLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), $"{AppDisplayName}.lnk");
                SHChangeNotifyPath(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, desktopLnk, IntPtr.Zero);
            }
            if (opts.StartMenuShortcut)
            {
                string startLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), AppFolderName, $"{AppDisplayName}.lnk");
                SHChangeNotifyPath(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, startLnk, IntPtr.Zero);
            }
        }

        internal static void PerformUninstall(string installDir, bool silent)
        {
            var lp = FindPack(DetectOsLanguageCode());
            foreach (var pName in new[] { "STORM PS4 PKG SENDER", "storm_ps4_pkg_sender" })
            {
                foreach (var p in Process.GetProcessesByName(pName))
                {
                    try { p.Kill(); p.WaitForExit(1500); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UninstallKillProcess] {ex.Message}"); }
                }
            }

            RemoveFirewallRules(AppDisplayName);
            try
            {
                string desktopLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), $"{AppDisplayName}.lnk");
                if (File.Exists(desktopLnk)) File.Delete(desktopLnk);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UninstallDesktopLnk] {ex.Message}"); }
            try
            {
                string startDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), AppFolderName);
                if (Directory.Exists(startDir)) Directory.Delete(startDir, recursive: true);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UninstallStartMenu] {ex.Message}"); }
            try
            {
                Registry.CurrentUser.DeleteSubKeyTree(UninstallSubKey, throwOnMissingSubKey: false);
                Registry.CurrentUser.DeleteSubKeyTree(LegacyUninstallSubKey, throwOnMissingSubKey: false);
                Registry.CurrentUser.DeleteSubKeyTree(StormAppRegSubKey, throwOnMissingSubKey: false);
                Registry.LocalMachine.DeleteSubKeyTree(UninstallSubKey, throwOnMissingSubKey: false);
                Registry.LocalMachine.DeleteSubKeyTree(LegacyUninstallSubKey, throwOnMissingSubKey: false);
                UpdateInstalledAppsRegistry(installDir, "", remove: true);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UninstallRegistry] {ex.Message}"); }
            bool assocRemoved = false;
            try
            {
                using var extKey = Registry.CurrentUser.OpenSubKey(@"Software\Classes\.pkg", writable: true);
                if (string.Equals(extKey?.GetValue("") as string, "STORM.PS4.PKG", StringComparison.OrdinalIgnoreCase))
                {
                    extKey?.DeleteValue("", throwOnMissingValue: false);
                    assocRemoved = true;
                }
                using var progCheck = Registry.CurrentUser.OpenSubKey(@"Software\Classes\STORM.PS4.PKG");
                if (progCheck != null)
                {
                    assocRemoved = true;
                }
                Registry.CurrentUser.DeleteSubKeyTree(@"Software\Classes\STORM.PS4.PKG", throwOnMissingSubKey: false);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UninstallAssocPkg] {ex.Message}"); }

            string? safeCleanupDir = null;
            if (!string.IsNullOrWhiteSpace(installDir) && Directory.Exists(installDir))
            {
                string full = Path.GetFullPath(installDir).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
                bool hasAppMarker = File.Exists(Path.Combine(full, ExeName)) || File.Exists(Path.Combine(full, UninstallExeName));
                bool isUnsafeRoot =
                    string.IsNullOrWhiteSpace(full)
                    || string.Equals(full, Path.GetPathRoot(full)?.TrimEnd(Path.DirectorySeparatorChar), StringComparison.OrdinalIgnoreCase)
                    || string.Equals(full, Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory).TrimEnd(Path.DirectorySeparatorChar), StringComparison.OrdinalIgnoreCase)
                    || string.Equals(full, Environment.GetFolderPath(Environment.SpecialFolder.UserProfile).TrimEnd(Path.DirectorySeparatorChar), StringComparison.OrdinalIgnoreCase)
                    || string.Equals(full, Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles).TrimEnd(Path.DirectorySeparatorChar), StringComparison.OrdinalIgnoreCase)
                    || string.Equals(full, Environment.GetFolderPath(Environment.SpecialFolder.System).TrimEnd(Path.DirectorySeparatorChar), StringComparison.OrdinalIgnoreCase)
                    || full.EndsWith("\\Downloads", StringComparison.OrdinalIgnoreCase);
                if (hasAppMarker && !isUnsafeRoot)
                {
                    safeCleanupDir = full;
                }
            }

            if (assocRemoved)
            {
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST | SHCNF_FLUSHNOWAIT, IntPtr.Zero, IntPtr.Zero);
            }
            if (!silent)
            {
                MessageBox.Show(lp.UninstDone, lp.UninstTitle, MessageBoxButtons.OK, MessageBoxIcon.Information);
            }

            if (safeCleanupDir != null)
            {
                string psScript = "for ($i = 0; $i -lt 15; $i++) { Start-Sleep -Milliseconds 250; Remove-Item -LiteralPath $env:STORM_UNINSTALL_DIR -Recurse -Force -ErrorAction SilentlyContinue; if (-not (Test-Path -LiteralPath $env:STORM_UNINSTALL_DIR)) { break } }";
                var psi = new ProcessStartInfo
                {
                    FileName = Path.Combine(Environment.SystemDirectory, "WindowsPowerShell", "v1.0", "powershell.exe"),
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    WindowStyle = ProcessWindowStyle.Hidden
                };
                psi.Environment["STORM_UNINSTALL_DIR"] = safeCleanupDir;
                psi.ArgumentList.Add("-NoProfile");
                psi.ArgumentList.Add("-WindowStyle");
                psi.ArgumentList.Add("Hidden");
                psi.ArgumentList.Add("-Command");
                psi.ArgumentList.Add(psScript);
                try { Process.Start(psi); } catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UninstallCleanupPs] {ex.Message}"); }
            }
        }

        private static void UpdateInstalledAppsRegistry(string installDir, string exePath, bool remove)
        {
            try
            {
                string appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
                string stormDir = Path.Combine(appData, "STORM");
                Directory.CreateDirectory(stormDir);
                string regPath = Path.Combine(stormDir, "installed_apps.json");
                JsonObject root = new();
                if (File.Exists(regPath))
                {
                    try
                    {
                        if (JsonNode.Parse(File.ReadAllText(regPath)) is JsonObject existing)
                            root = existing;
                    }
                    catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:ParseInstalledApps] {ex.Message}"); }
                }
                if (remove)
                {
                    root.Remove("STORM_PS4_PKG_SENDER");
                }
                else
                {
                    root["STORM_PS4_PKG_SENDER"] = new JsonObject
                    {
                        ["displayName"] = AppDisplayName,
                        ["version"] = AppVersion,
                        ["installLocation"] = installDir,
                        ["exePath"] = exePath,
                        ["uriScheme"] = "storm://ps4-pkg-sender/",
                        ["updatedAt"] = DateTime.UtcNow.ToString("O")
                    };
                }
                string tmp = regPath + ".tmp";
                File.WriteAllText(tmp, root.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
                File.Move(tmp, regPath, overwrite: true);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UpdateInstalledAppsRegistry] {ex.Message}"); }
        }

        private static void RunNetsh(params string[] args)
        {
            try
            {
                var psi = new ProcessStartInfo
                {
                    FileName = Path.Combine(Environment.SystemDirectory, "netsh.exe"),
                    UseShellExecute = false,
                    CreateNoWindow = true
                };
                foreach (var a in args) psi.ArgumentList.Add(a);
                using var p = Process.Start(psi);
                p?.WaitForExit(4000);
            }
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:RunNetsh] {ex.Message}"); }
        }

        private static void AddFirewallRules(string exePath, string name)
        {
            RemoveFirewallRules(name);
            foreach (var dir in new[] { "in", "out" })
            {
                RunNetsh("advfirewall", "firewall", "add", "rule", $"name={name} ({dir})", $"dir={dir}", "action=allow", "profile=any", $"program={exePath}", "enable=yes");
            }
            RunNetsh("advfirewall", "firewall", "add", "rule", $"name={name} HTTP", "dir=in", "action=allow", "profile=any", "protocol=TCP", "localport=8899,12800-12820", "enable=yes");
            RunNetsh("advfirewall", "firewall", "add", "rule", $"name={name} UDP Discovery (in)", "dir=in", "action=allow", "profile=any", "protocol=UDP", "localport=12814", "enable=yes");
            RunNetsh("advfirewall", "firewall", "add", "rule", $"name={name} UDP Discovery (out)", "dir=out", "action=allow", "profile=any", "protocol=UDP", "remoteport=12814", "enable=yes");
            RunNetsh("advfirewall", "firewall", "add", "rule", $"name={name} Remote Play (UDP)", "dir=in", "action=allow", "profile=any", "protocol=UDP", "localport=987,9295-9297", "enable=yes");
            RunNetsh("advfirewall", "firewall", "add", "rule", $"name={name} Remote Play (TCP)", "dir=in", "action=allow", "profile=any", "protocol=TCP", "localport=9295", "enable=yes");
        }

        private static void RemoveFirewallRules(string name)
        {
            RunNetsh("advfirewall", "firewall", "delete", "rule", $"name={name} (in)");
            RunNetsh("advfirewall", "firewall", "delete", "rule", $"name={name} (out)");
            RunNetsh("advfirewall", "firewall", "delete", "rule", $"name={name} HTTP");
            RunNetsh("advfirewall", "firewall", "delete", "rule", $"name={name} UDP Discovery (in)");
            RunNetsh("advfirewall", "firewall", "delete", "rule", $"name={name} UDP Discovery (out)");
            RunNetsh("advfirewall", "firewall", "delete", "rule", $"name={name} Remote Play (UDP)");
            RunNetsh("advfirewall", "firewall", "delete", "rule", $"name={name} Remote Play (TCP)");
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
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:ExtractResource] {ex.Message}"); }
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
            catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:CreateShortcut] {ex.Message}"); }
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

            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);

            if (uninstall)
            {
                string dir = "";
                try
                {
                    using var k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\STORM PS4 PKG SENDER");
                    dir = k?.GetValue("InstallLocation") as string ?? "";
                }
                catch (Exception ex) { System.Diagnostics.Debug.WriteLine($"[StormInstaller:UninstallReadInstallLocation] {ex.Message}"); }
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
                        InstallerForm.LaunchAppDeElevated(exePath, target);
                    }
                }
                return;
            }

            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new InstallerForm());
        }
    }
}
